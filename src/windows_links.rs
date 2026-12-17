//! The menu, welcome screen and Settings share one Windows link operation.
//! The worker can outlive a native window without holding its renderer.
use std::sync::{Arc, OnceLock};

use crate::backend::Waker;
use crate::integration::Status;

type Reply = Arc<OnceLock<Result<Status, String>>>;

#[derive(Clone, Copy)]
pub(crate) enum Request {
    Refresh,
    Links(bool),
    Router(bool),
    RestoreAll,
}

struct Visit {
    frame: u64,
    started: f64,
    focused: bool,
}

pub(crate) struct Monitor {
    waker: Waker,
    reply: Option<Reply>,
    visit: Option<Visit>,
    refresh_startup: bool,
    #[cfg(test)]
    simulated: Status,
}

impl Monitor {
    pub(crate) fn new(waker: &Waker) -> Self {
        Self {
            waker: waker.clone(),
            reply: None,
            visit: None,
            refresh_startup: false,
            #[cfg(test)]
            simulated: Status::default(),
        }
    }

    pub(crate) fn window_gone(&mut self) {
        // Each window starts its own egui clock. Keep only unfinished work.
        self.visit = None;
        let _ = self.reply.take_if(|reply| reply.get().is_some());
    }

    /// A restore can finish after Settings has closed or the window has gone.
    pub(crate) fn take_startup_refresh(&mut self) -> bool {
        if self.refresh_startup
            && self
                .reply
                .as_ref()
                .is_none_or(|reply| reply.get().is_some())
        {
            self.refresh_startup = false;
            return true;
        }
        false
    }

    pub(crate) fn check(&mut self, ctx: &egui::Context, request: Option<Request>) -> Reply {
        let frame = ctx.cumulative_frame_nr();
        let (focused, now) = ctx.input(|i| (i.focused, i.time));
        if let Some(reply) = &self.reply {
            let recent = self.visit.as_ref().is_some_and(|last| {
                let continuous = frame.saturating_sub(last.frame) <= 1;
                let returned = focused && !last.focused;
                !returned && (continuous || now - last.started < 2.0)
            });
            if reply.get().is_none() || (request.is_none() && recent) {
                let last = self.visit.get_or_insert(Visit {
                    frame,
                    started: now,
                    focused,
                });
                last.frame = frame;
                // Remember a focus loss until a fresh query starts. If the
                // user returns while the worker is busy, its wake will give
                // us another frame to recheck the Windows selection.
                last.focused &= focused;
                return reply.clone();
            }
        }
        let result = Reply::default();
        self.visit = Some(Visit {
            frame,
            started: now,
            focused,
        });
        self.reply = Some(result.clone());
        self.refresh_startup |= matches!(request, Some(Request::RestoreAll));
        self.launch(request, &result);
        result
    }

    #[cfg(test)]
    fn launch(&mut self, request: Option<Request>, result: &Reply) {
        // Tests drive real controls without modifying Windows associations.
        match request {
            Some(Request::Links(enable)) => {
                self.simulated.links = enable;
                self.simulated.listed = enable;
                self.simulated.effective = false;
            }
            Some(Request::Router(enable)) => self.simulated.router.registered = enable,
            Some(Request::RestoreAll) => self.simulated = Status::default(),
            _ => {}
        }
        let _ = result.set(Ok(self.simulated.clone()));
        self.waker.wake();
    }

    #[cfg(not(test))]
    fn launch(&self, request: Option<Request>, result: &Reply) {
        use crate::integration::{self, Operation};

        let reply = result.clone();
        let wake = self.waker.clone();
        if let Err(e) = std::thread::Builder::new()
            .name("protocol".into())
            .spawn(move || {
                let answer = match request {
                    Some(Request::Router(true)) => integration::apply(Operation::RegisterRouter),
                    Some(Request::Router(false)) => integration::apply(Operation::RemoveRouter),
                    Some(Request::Links(true)) => integration::enable_links(),
                    Some(Request::Links(false)) => integration::apply(Operation::RestoreLinks),
                    Some(Request::RestoreAll) => integration::apply(Operation::RestoreAll),
                    _ => Ok(()),
                }
                .and_then(|()| integration::status());
                if let Err(e) = &answer {
                    log::warn!("Protocol integration failed: {e}");
                }
                let _ = reply.set(answer.map_err(|e| e.to_string()));
                wake.wake();
            })
        {
            let _ = result.set(Err(e.to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_shares_a_single_protocol_snapshot_across_frames() {
        let ctx = egui::Context::default();
        let mut links = Monitor::new(&Waker::default());
        let mut snapshot = None;
        for _ in 0..240 {
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let next = links.check(ui.ctx(), None);
                if let Some(first) = &snapshot {
                    assert!(Arc::ptr_eq(first, &next));
                } else {
                    snapshot = Some(next);
                }
            });
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn menu_reuses_recent_checks_until_expiry_focus_return_or_action() {
        let ctx = egui::Context::default();
        let mut links = Monitor::new(&Waker::default());
        let frame = |time, focused| {
            let input = egui::RawInput {
                time: Some(time),
                focused,
                ..Default::default()
            };
            ctx.run_ui(input, |_| {}).drop_without_applying_deltas();
        };
        frame(0.0, true);
        let first = links.check(&ctx, None);
        frame(0.5, true);
        frame(1.0, true);
        assert!(Arc::ptr_eq(&first, &links.check(&ctx, None)));
        frame(1.5, true);
        frame(2.1, true);
        let expired = links.check(&ctx, None);
        assert!(!Arc::ptr_eq(&first, &expired));
        frame(2.2, false);
        assert!(Arc::ptr_eq(&expired, &links.check(&ctx, None)));
        frame(2.3, true);
        let returned = links.check(&ctx, None);
        assert!(!Arc::ptr_eq(&expired, &returned));
        let changed = links.check(&ctx, Some(Request::Links(true)));
        assert!(!Arc::ptr_eq(&returned, &changed));
        assert!(changed.get().unwrap().as_ref().unwrap().links);
        let refresh = links.check(&ctx, Some(Request::Refresh));
        assert!(!Arc::ptr_eq(&changed, &refresh));
    }

    #[test]
    fn returning_during_a_pending_check_refreshes_once_after_completion() {
        let ctx = egui::Context::default();
        let mut links = Monitor::new(&Waker::default());
        let pending = Reply::default();
        links.reply = Some(pending.clone());
        for focused in [false, true, true] {
            let input = egui::RawInput {
                focused,
                ..Default::default()
            };
            ctx.run_ui(input, |_| {}).drop_without_applying_deltas();
            assert!(Arc::ptr_eq(&pending, &links.check(&ctx, None)));
        }
        pending.set(Ok(Status::default())).unwrap();
        let fresh = links.check(&ctx, None);
        assert!(!Arc::ptr_eq(&pending, &fresh));
        assert!(Arc::ptr_eq(&fresh, &links.check(&ctx, None)));
    }

    #[test]
    fn restore_requests_one_startup_refresh_even_if_settings_closed() {
        let ctx = egui::Context::default();
        let mut links = Monitor::new(&Waker::default());
        links.check(&ctx, Some(Request::Links(true)));
        assert!(!links.take_startup_refresh());
        links.check(&ctx, Some(Request::RestoreAll));
        links.window_gone();
        assert!(links.take_startup_refresh());
        assert!(!links.take_startup_refresh());
    }

    #[test]
    fn closing_the_window_preserves_a_pending_check_and_releases_a_finished_one() {
        let waker = Waker::default();
        let mut links = Monitor::new(&waker);
        let pending = Reply::default();
        links.reply = Some(pending.clone());
        links.window_gone();
        let ctx = egui::Context::default();
        assert!(Arc::ptr_eq(&pending, &links.check(&ctx, None)));
        pending.set(Ok(Status::default())).unwrap();
        assert!(Arc::ptr_eq(&pending, &links.check(&ctx, None)));
        links.window_gone();
        assert_eq!(Arc::strong_count(&pending), 1);
        let restored = egui::Context::default();
        assert!(!Arc::ptr_eq(&pending, &links.check(&restored, None)));
    }
}
