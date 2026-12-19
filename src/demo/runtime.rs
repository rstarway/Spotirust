//! A scripted, paused Windows renderer run. Compiled only with the demo feature.
//! The parent measures residency. Sample caches only at phase boundaries.
use std::time::{Duration, Instant};

use crate::app::App;
use crate::model::{Action, Page};

#[cfg(feature = "demo-memory")]
mod memory;
#[cfg(feature = "demo-memory")]
pub use memory::Meter;

const SETTLE: Duration = Duration::from_secs(16);
const MENU_CLOSE: usize = 44;
const MENU_END: usize = MENU_CLOSE * 2;
const NAV_END: usize = MENU_END + 75;

pub struct Probe {
    fixed_page: Option<Page>,
    cycle: u32,
    cycles: u32,
    rest: Duration,
    opening: Instant,
    first_draw: Duration,
    idle_draws: usize,
    settling: bool,
    frame: usize,
    draw_time: Duration,
    released: Option<Instant>,
    menu_latency: [Option<Duration>; 2],
    draws: Vec<u128>,
    last_draw: Option<Instant>,
    intervals: Vec<u128>,
    idle: Option<Instant>,
    hidden: Option<Instant>,
}

pub fn start(app: &mut App, cycles: u32, rest: Duration) {
    assert!(app.offline);
    app.open(Page::Artist("art0".into()));
    begin(app, cycles, rest, None);
}

/// Keep the cold Home baseline independent of artist and menu allocations.
pub fn start_home(app: &mut App, rest: Duration) {
    assert!(app.offline);
    super::apply_flags(app, Some("home"), Some("playing-next"));
    begin(app, 1, rest, Some(Page::Home));
}

pub fn start_playlist(app: &mut App, rest: Duration, banner: bool) {
    assert!(app.offline);
    super::apply_flags(
        app,
        Some("playlist:pl1"),
        banner.then_some("playlist-banner"),
    );
    begin(app, 1, rest, Some(Page::Playlist("pl1".into())));
}

fn begin(app: &mut App, cycles: u32, rest: Duration, fixed_page: Option<Page>) {
    app.remote.as_mut().expect("demo snapshot").state.is_playing = false;
    log::info!("probe cycle=1 phase=opening");
    app.runtime_probe = Some(Probe {
        fixed_page,
        cycle: 1,
        cycles,
        rest,
        opening: Instant::now(),
        first_draw: Duration::ZERO,
        idle_draws: 0,
        settling: false,
        frame: 0,
        draw_time: Duration::ZERO,
        released: None,
        menu_latency: [None; 2],
        draws: Vec::with_capacity(MENU_END),
        last_draw: None,
        intervals: Vec::with_capacity(MENU_END),
        idle: None,
        hidden: None,
    });
}

/// A control in the same process image, with the same egui inputs and cache
/// lifecycle. No native renderer, swap chain, window or desktop interaction.
pub fn run_headless(app: &mut App, waker: &crate::backend::Waker, size: [f32; 2]) {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
    let background = egui::Context::default();
    loop {
        log::info!("probe headless renderer");
        let ctx = egui::Context::default();
        waker.attach(&ctx);
        app.attach(&ctx);
        while !app.hide_intent {
            let mut input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            app.runtime_probe.as_mut().expect("probe").input(&mut input);
            let mut output = ctx.run_ui(input, |ui| {
                app.background_frame(&ctx);
                let start = Instant::now();
                app.frame_ui(ui);
                app.runtime_probe
                    .as_mut()
                    .expect("probe")
                    .drawn(start.elapsed());
            });
            let probe = app.runtime_probe.as_mut().expect("probe");
            probe.frame_done(&output);
            output.textures_delta.clear();
            // Presentation normally consumes the shapes before the idle pause.
            drop(output);
            if let Some(start) = probe.idle {
                // A fixed page starts idle on its first frame. Without a native event
                // loop the image workers cannot wake us to upload their results.
                // Draw through the same first second excluded from idle counts.
                let elapsed = start.elapsed();
                let wait = probe.rest.saturating_sub(elapsed);
                std::thread::sleep(
                    if probe.fixed_page.is_some() && elapsed < Duration::from_secs(1) {
                        wait.min(Duration::from_millis(16))
                    } else {
                        wait
                    },
                );
            }
        }
        waker.detach();
        app.window_gone();
        drop(ctx);
        loop {
            app.background_frame(&background);
            if app.quit_requested {
                return;
            }
            if app.wants_show {
                break;
            }
            let probe = app.runtime_probe.as_ref().expect("probe");
            let rest = if probe.settling { SETTLE } else { probe.rest };
            let start = probe.hidden.expect("in background");
            std::thread::sleep(rest.saturating_sub(start.elapsed()));
        }
    }
}

// Fastframe measures a newly opened menu in an invisible pass. Only the
// final output can confirm that the command row survived sizing and clipping.
fn shows_menu(output: &egui::FullOutput) -> bool {
    fn contains_command(shape: &egui::epaint::Shape, clip: egui::Rect) -> bool {
        match shape {
            egui::epaint::Shape::Text(text) => {
                text.opacity_factor > 0.0
                    && text.galley.job.text.contains("Ctrl+K")
                    && clip.intersect(text.visual_bounding_rect()).is_positive()
            }
            egui::epaint::Shape::Vec(children) => {
                children.iter().any(|child| contains_command(child, clip))
            }
            _ => false,
        }
    }
    output
        .shapes
        .iter()
        .rev()
        .any(|s| contains_command(&s.shape, s.clip_rect))
}

fn p95_and_max(samples: &mut [u128]) -> (u128, u128) {
    if samples.is_empty() {
        return (0, 0);
    }
    samples.sort_unstable();
    (
        samples[(samples.len() * 95).div_ceil(100) - 1],
        samples[samples.len() - 1],
    )
}

impl Probe {
    /// Only read aggregate sizes at phase boundaries. Never record image
    /// labels or hold the window's device across teardown.
    #[cfg(feature = "demo-memory")]
    pub fn sample_device(&self, device: &wgpu::Device) {
        if self.fixed_page.is_some() {
            return;
        }
        let phase = match self.frame {
            MENU_END => "menu",
            NAV_END => "navigation",
            _ => return,
        };
        if let Some(report) = device.generate_allocator_report() {
            log::info!(
                "probe gpu cycle={} phase={phase} used={} reserved={} blocks={} allocations={}",
                self.cycle,
                report.total_allocated_bytes,
                report.total_reserved_bytes,
                report.blocks.len(),
                report.allocations.len()
            );
        }
    }

    fn sample(&self, app: &App, phase: &str) {
        let (pending, encoded, scaled) = app.backend.art().probe_art_bytes();
        let rows = app.table_rows_retained_bytes();
        if phase == "idle"
            && let Some(Page::Playlist(id)) = &self.fixed_page
        {
            let playlist = app.playlist_pages[id]
                .playlist
                .get()
                .expect("demo playlist");
            let art = app.backend.art();
            let cover = playlist
                .images
                .iter()
                .any(|img| img.width == img.height && art.has_copy(&img.url));
            let banner = playlist
                .banner_image()
                .is_some_and(|img| art.has_copy(&img.url));
            log::info!("probe playlist cover={cover} banner={banner}");
        }
        #[cfg(feature = "demo-memory")]
        let heap = memory::sample();
        #[cfg(not(feature = "demo-memory"))]
        let heap = "";
        log::info!(
            "probe stats cycle={} phase={phase} pending={pending} encoded={encoded} scaled={scaled} rows={rows}{heap}",
            self.cycle
        );
    }

    /// egui events are local to the demo. No OS pointer input is generated.
    pub fn input(&mut self, input: &mut egui::RawInput) {
        input.events.clear();
        if self.fixed_page.is_some() || self.frame > MENU_END + 1 {
            return;
        }
        let pos = egui::pos2(27.0, 28.0);
        let step = self.frame % MENU_CLOSE;
        match step {
            7 => input.events.push(egui::Event::PointerMoved(pos)),
            8 | 9 => {
                if step == 9 {
                    self.released = Some(Instant::now());
                }
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: step == 8,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            0 | 1 if self.frame >= MENU_CLOSE => input.events.push(egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: step == 0,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }),
            _ => {}
        }
    }

    pub fn drawn(&mut self, elapsed: Duration) {
        self.draw_time += elapsed;
    }

    /// Advance the input script once per output, even if egui redid layout.
    /// This ends before presentation to the monitor.
    pub fn frame_done(&mut self, output: &egui::FullOutput) {
        let now = Instant::now();
        let elapsed = std::mem::take(&mut self.draw_time);
        if self.frame == 0 {
            self.first_draw = now.duration_since(self.opening);
        }
        // Exclude the transition into the pause and the scheduled close.
        if let Some(idle) = self.idle {
            let elapsed = idle.elapsed();
            if elapsed >= Duration::from_secs(1) && elapsed < self.rest {
                self.idle_draws += 1;
            }
        }
        if self.fixed_page.is_none() && self.frame < MENU_END {
            let visible = shows_menu(output);
            if self.frame == MENU_CLOSE + 6 {
                assert!(!visible, "the menu did not close before the second click");
            }
            if visible {
                if let Some(start) = self.released.take() {
                    self.menu_latency[self.frame / MENU_CLOSE] = Some(now.duration_since(start));
                }
                if let Some(previous) = self.last_draw.replace(now) {
                    self.intervals
                        .push(now.duration_since(previous).as_micros());
                }
                self.draws.push(elapsed.as_micros());
            } else {
                self.last_draw = None;
            }
        }
        self.frame += 1;
    }

    pub(crate) fn tick(&mut self, app: &mut App, ctx: &egui::Context) {
        let now = Instant::now();
        let snapshot = app.remote.as_mut().expect("demo snapshot");
        assert!(app.offline && !snapshot.state.is_playing);
        snapshot.received_at = now;
        let cycle = self.cycle;
        if app.window_hidden {
            let start = *self.hidden.get_or_insert_with(|| {
                log::info!("probe cycle={cycle} phase=hidden");
                now
            });
            let rest = if self.settling { SETTLE } else { self.rest };
            if let Some(wait) = rest.checked_sub(start.elapsed()) {
                ctx.request_repaint_after(wait);
                return;
            }
            self.sample(app, if self.settling { "settled" } else { "hidden" });
            if !self.settling && (cycle == 1 || cycle == self.cycles) {
                self.settling = true;
                self.hidden = Some(now);
                log::info!("probe cycle={cycle} phase=settled");
                ctx.request_repaint_after(SETTLE);
            } else if cycle == self.cycles {
                log::info!("probe cycle={cycle} phase=complete");
                app.actions.push(Action::Quit);
            } else {
                self.cycle += 1;
                self.frame = 0;
                self.idle = None;
                self.hidden = None;
                self.settling = false;
                self.draws.clear();
                self.intervals.clear();
                self.last_draw = None;
                self.released = None;
                self.menu_latency = [None; 2];
                self.idle_draws = 0;
                log::info!("probe cycle={} phase=opening", self.cycle);
                self.opening = Instant::now();
                app.open_link("spotify:artist:art0".into());
            }
            return;
        }
        if app.hide_intent || ctx.current_pass_index() > 0 {
            return;
        }
        if let Some(page) = &self.fixed_page {
            assert_eq!(app.page(), page);
            self.pause_then_close(app, ctx, now);
            return;
        }
        if self.frame == 0 {
            assert_eq!(app.page(), &Page::Artist("art0".into()));
            log::info!("probe cycle={cycle} phase=artist");
        }
        if self.frame == MENU_END {
            let samples = self.draws.len();
            assert!(samples >= 60, "only {samples} visible menu frames");
            let open = self.draws[0];
            let [first, repeat] = self
                .menu_latency
                .map(|t| t.expect("missing menu output").as_micros());
            log::info!(
                "probe menu cycle={cycle} first_output_us={first} repeat_output_us={repeat}"
            );
            let (draw_p95, _) = p95_and_max(&mut self.draws);
            let (interval_p95, interval_max) = p95_and_max(&mut self.intervals);
            log::info!(
                "probe cycle={cycle} phase=navigation menu_frames={samples} open_us={open} p95_us={draw_p95} interval_p95_us={interval_p95} interval_max_us={interval_max}"
            );
        }
        if (MENU_END..NAV_END).contains(&self.frame) {
            let step = self.frame - MENU_END;
            if step.is_multiple_of(3) {
                app.open(match (step / 3) % 5 {
                    0 => Page::Home,
                    1 => Page::Playlist("pl1".into()),
                    2 => Page::Album("alb0".into()),
                    3 => Page::LikedSongs,
                    _ => Page::Artist("art0".into()),
                });
            }
        }
        if self.frame < NAV_END {
            ctx.request_repaint();
        } else {
            self.pause_then_close(app, ctx, now);
        }
    }

    fn pause_then_close(&mut self, app: &mut App, ctx: &egui::Context, now: Instant) {
        let cycle = self.cycle;
        let start = *self.idle.get_or_insert_with(|| {
            log::info!("probe cycle={cycle} phase=idle");
            now
        });
        if let Some(wait) = self.rest.checked_sub(start.elapsed()) {
            ctx.request_repaint_after(wait);
        } else {
            log::info!(
                "probe lifecycle cycle={cycle} first_draw_us={} rest_seconds={} idle_draws={}",
                self.first_draw.as_micros(),
                self.rest.as_secs(),
                self.idle_draws
            );
            self.sample(app, "idle");
            // The private test desktop has no tray. Enter the same shell
            // lifecycle as a confirmed close-to-tray request.
            app.hide_intent = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
