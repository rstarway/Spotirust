//! One disk lookup for the current desktop media cover. Never hold the
//! caller's mutex across filesystem operations or a repaint.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

#[derive(Default)]
pub(super) struct MediaFile {
    current: Option<(Arc<str>, Status)>,
    probing: bool,
}

enum Status {
    Waiting,
    Missing,
    AwaitingWrite(Weak<()>),
    Ready(PathBuf),
}

#[derive(Debug, PartialEq)]
pub(super) enum Lookup {
    Probe(Arc<str>),
    Pending,
    Missing,
    Ready(PathBuf),
}

impl MediaFile {
    pub(super) fn lookup(&mut self, url: &str) -> Lookup {
        if self
            .current
            .as_ref()
            .is_some_and(|(key, _)| key.as_ref() != url)
        {
            self.clear();
        }
        let (key, status) = self
            .current
            .get_or_insert_with(|| (Arc::from(url), Status::Waiting));
        match status {
            Status::Ready(path) => Lookup::Ready(path.clone()),
            Status::Missing => Lookup::Missing,
            Status::AwaitingWrite(writer) if writer.strong_count() > 0 => Lookup::Pending,
            _ if self.probing => Lookup::Pending,
            Status::Waiting | Status::AwaitingWrite(_) => {
                *status = Status::Waiting;
                self.probing = true;
                Lookup::Probe(key.clone())
            }
        }
    }

    /// Wake once to use the result or check the newest song. A write that
    /// finished while metadata was being read takes precedence over a miss.
    pub(super) fn finish(&mut self, probe: &Arc<str>, path: Option<PathBuf>) -> bool {
        self.probing = false;
        let Some((key, status @ Status::Waiting)) = &mut self.current else {
            return false;
        };
        if Arc::ptr_eq(key, probe) {
            *status = path.map_or(Status::Missing, Status::Ready);
        }
        true
    }

    /// The download finished before the writer. Suppress repeat requests
    /// without holding the image or a cache entry for every song. A failed
    /// writer's generation expires during normal cache maintenance.
    pub(super) fn await_write(&mut self, url: &str, generation: &Arc<()>) {
        if let Some((key, status @ Status::Missing)) = &mut self.current
            && key.as_ref() == url
        {
            *status = Status::AwaitingWrite(Arc::downgrade(generation));
        }
    }

    pub(super) fn published(&mut self, url: &str, path: &Path) -> bool {
        if let Some((key, status)) = &mut self.current
            && key.as_ref() == url
            && !matches!(status, Status::Ready(_))
        {
            *status = Status::Ready(path.to_owned());
            return true;
        }
        false
    }

    pub(super) fn discard(&mut self, url: &str) {
        if self
            .current
            .as_ref()
            .is_some_and(|(key, _)| key.as_ref() == url)
        {
            self.clear();
        }
    }

    pub(super) fn clear(&mut self) {
        // Keep the worker slot occupied until the old lookup returns.
        self.current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(file: &mut MediaFile, url: &str) -> Arc<str> {
        let Lookup::Probe(key) = file.lookup(url) else {
            panic!("expected a new probe");
        };
        key
    }

    #[test]
    fn repeated_frames_share_one_probe_even_on_a_miss() {
        let mut file = MediaFile::default();
        let key = probe(&mut file, "cover");
        for _ in 0..1_000 {
            assert_eq!(file.lookup("cover"), Lookup::Pending);
        }
        assert!(file.finish(&key, None));
        for _ in 0..1_000 {
            assert_eq!(file.lookup("cover"), Lookup::Missing);
        }
        assert!(!file.published("other", Path::new("other")));
        assert!(file.published("cover", Path::new("file")));
        assert!(!file.published("cover", Path::new("file")));
        assert_eq!(file.lookup("cover"), Lookup::Ready("file".into()));
    }

    #[test]
    fn a_failed_write_can_be_checked_again_when_its_generation_retires() {
        let mut file = MediaFile::default();
        let key = probe(&mut file, "a");
        file.finish(&key, None);
        let writer = Arc::new(());
        file.await_write("a", &writer);
        assert_eq!(file.lookup("a"), Lookup::Pending);
        drop(writer);
        let retry = probe(&mut file, "a");
        assert!(file.finish(&retry, None));
        assert_eq!(file.lookup("a"), Lookup::Missing);
    }

    #[test]
    fn a_late_miss_cannot_hide_a_completed_write() {
        let mut file = MediaFile::default();
        let key = probe(&mut file, "a");
        assert!(file.published("a", Path::new("new")));
        assert!(!file.finish(&key, None));
        file.discard("b");
        assert_eq!(file.lookup("a"), Lookup::Ready("new".into()));
        file.discard("a");
        probe(&mut file, "a");
    }

    #[test]
    fn rapid_switches_leave_only_the_last_song_to_check() {
        let mut file = MediaFile::default();
        let first = probe(&mut file, "first");
        for i in 0..1_000 {
            assert_eq!(file.lookup(&i.to_string()), Lookup::Pending);
        }
        assert!(file.finish(&first, Some("old".into())));
        let last = probe(&mut file, "999");
        assert!(file.finish(&last, Some("last".into())));
        assert_eq!(file.lookup("999"), Lookup::Ready("last".into()));
    }

    #[test]
    fn clearing_and_requesting_the_same_url_rejects_the_previous_path() {
        let mut file = MediaFile::default();
        let old = probe(&mut file, "a");
        file.clear();
        assert_eq!(file.lookup("a"), Lookup::Pending);
        assert!(file.finish(&old, Some("stale".into())));
        let new = probe(&mut file, "a");
        file.clear();
        assert!(!file.finish(&new, None));
        assert!(!file.published("a", Path::new("late")));
    }
}
