//! Opt-in Windows measurements for the packaged player. Never record the
//! contents of an input event. No samples or extra repaints in normal runs.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const CAPACITY: usize = 4096;

#[derive(Default)]
pub(super) struct Timings {
    drew_frame: bool,
    started: Option<(Instant, bool)>,
    previous_input_frame: Option<Instant>,
    native_dpi: u32,
    count: usize,
    by_dpi: BTreeMap<u32, Samples>,
}

#[derive(Default)]
struct Samples {
    input_to_output: Vec<u64>,
    consecutive_input_frames: Vec<u64>,
}

impl Timings {
    pub(super) fn enabled() -> Option<Box<Self>> {
        (std::env::var_os("SPOTIRUST_QA_TIMINGS").as_deref() == Some("1".as_ref()))
            .then(Box::default)
    }

    pub(super) fn input(&mut self, input: &egui::RawInput) {
        // Use the OS scale before applying app zoom. A frame on the
        // previous monitor is not a timing sample for the new one.
        let dpi = input
            .viewports
            .get(&input.viewport_id)
            .and_then(|viewport| viewport.native_pixels_per_point)
            .map_or(0, |scale| (96.0 * scale).round() as u32);
        if dpi != self.native_dpi {
            self.previous_input_frame = None;
            self.native_dpi = dpi;
        }
        let start = Instant::now();
        let active = input.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::PointerMoved(_)
                    | egui::Event::PointerButton { .. }
                    | egui::Event::Key { .. }
                    | egui::Event::MouseWheel { .. }
            )
        });
        self.started = Some((start, active));
    }

    pub(super) fn output(&mut self, drawn: bool) {
        if drawn && !self.drew_frame {
            self.drew_frame = true;
            log::info!("window_timing first_frame");
        }
        self.finish(Instant::now(), drawn);
    }

    fn finish(&mut self, end: Instant, drawn: bool) {
        let Some((start, true)) = self.started.take().filter(|_| drawn) else {
            self.previous_input_frame = None;
            return;
        };
        if self.count >= CAPACITY {
            return;
        }
        self.count += 1;
        let samples = self.by_dpi.entry(self.native_dpi).or_default();
        samples
            .input_to_output
            .push(micros(end.duration_since(start)));
        if let Some(previous) = self.previous_input_frame.replace(end) {
            samples
                .consecutive_input_frames
                .push(micros(end.duration_since(previous)));
        }
    }

    pub(super) fn report(&mut self) {
        for (dpi, samples) in &mut self.by_dpi {
            samples.report(*dpi);
        }
    }
}

impl Samples {
    fn report(&mut self, dpi: u32) {
        for (name, values) in [
            ("input_to_output", &mut self.input_to_output),
            (
                "consecutive_input_frames",
                &mut self.consecutive_input_frames,
            ),
        ] {
            if let Some([median, p95, max]) = summary(values) {
                log::info!(
                    "window_timing metric={name} count={} median_us={median} p95_us={p95} max_us={max} dpi={dpi}",
                    values.len()
                );
            }
        }
    }
}

fn micros(duration: Duration) -> u64 {
    duration.as_micros().min(u64::MAX as u128) as u64
}

fn summary(values: &mut [u64]) -> Option<[u64; 3]> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let percentile = |p: usize| values[(values.len() * p).div_ceil(100) - 1];
    Some([percentile(50), percentile(95), percentile(100)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_or_minimized_frames_break_the_input_series() {
        let t = Instant::now();
        let mut probe = Timings::default();
        for (ms, active, drawn) in [
            (0, true, true),
            (10, true, true),
            (20, false, true),
            (90, true, true),
            (110, true, false),
            (150, true, true),
        ] {
            let start = t + Duration::from_millis(ms);
            probe.started = Some((start, active));
            probe.finish(start + Duration::from_millis(2), drawn);
        }
        assert_eq!(probe.by_dpi[&0].input_to_output, [2000; 4]);
        assert_eq!(probe.by_dpi[&0].consecutive_input_frames, [10000]);
    }

    #[test]
    fn native_scale_changes_start_a_new_frame_series() {
        let mut probe = Timings::default();
        let mut input = egui::RawInput::default();
        input
            .events
            .push(egui::Event::PointerMoved(egui::Pos2::ZERO));
        for scale in [1.0, 1.0, 1.5, 1.5, 2.0, 1.0] {
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            probe.input(&input);
            probe.finish(Instant::now(), true);
        }
        for (dpi, frames, pairs) in [(96, 3, 1), (144, 2, 1), (192, 1, 0)] {
            let samples = &probe.by_dpi[&dpi];
            assert_eq!(samples.input_to_output.len(), frames);
            assert_eq!(samples.consecutive_input_frames.len(), pairs);
        }
    }

    #[test]
    fn samples_are_bounded_and_percentiles_keep_slow_frames() {
        let mut probe = Timings::default();
        let start = Instant::now();
        for n in 1..=CAPACITY + 10 {
            probe.started = Some((start, true));
            probe.finish(start + Duration::from_micros(n as u64), true);
        }
        assert_eq!(probe.by_dpi[&0].input_to_output.len(), CAPACITY);
        assert_eq!(
            probe.by_dpi[&0].consecutive_input_frames.len(),
            CAPACITY - 1
        );
        assert_eq!(summary(&mut []), None);
        assert_eq!(summary(&mut [3, 1, 2, 500000]), Some([2, 500000, 500000]));
    }
}
