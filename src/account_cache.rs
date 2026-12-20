//! Account-scoped snapshots of what Spotify last showed.
//!
//! A restart shows the last good answer for the verified account at once,
//! while the app asks Spotify again behind it. A snapshot is metadata only;
//! a missing, corrupt, older-format or other account's file is ignored and
//! the data is fetched as if there were none.

use serde::{Deserialize, Serialize, de::DeserializeOwned};

const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cache<T> {
    version: u32,
    pub account_id: String,
    pub data: T,
}

impl<T> Cache<T> {
    pub fn new(account_id: String, data: T) -> Self {
        Self {
            version: VERSION,
            account_id,
            data,
        }
    }
}

pub async fn read<T: DeserializeOwned + Send + 'static>(
    path: &std::path::Path,
    account: &str,
) -> Option<T> {
    let cache: Cache<T> = read_snapshot(path).await?;
    (cache.version == VERSION && cache.account_id == account).then_some(cache.data)
}

pub async fn write<T: Serialize + Send + 'static>(
    path: &std::path::Path,
    cache: Cache<T>,
) -> std::io::Result<()> {
    write_snapshot(path, cache).await
}

/// Decode on the disk worker. Large libraries need no second full JSON buffer.
pub(crate) async fn read_snapshot<T: DeserializeOwned + Send + 'static>(
    path: &std::path::Path,
) -> Option<T> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || {
        crate::storage::check_cache_file(&path).ok()?;
        let file = std::fs::File::open(path).ok()?;
        serde_json::from_reader(std::io::BufReader::new(file)).ok()
    })
    .await
    .ok()?
}

/// Transfer ownership to the file worker, which serializes into the atomic
/// replacement file. A failed or partial write leaves the old snapshot intact.
pub(crate) async fn write_snapshot<T: Serialize + Send + 'static>(
    path: &std::path::Path,
    cache: T,
) -> std::io::Result<()> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || write_file(&path, cache))
        .await
        .map_err(std::io::Error::other)?
}

fn write_file<T: Serialize>(path: &std::path::Path, cache: T) -> std::io::Result<()> {
    use std::io::Write;

    crate::storage::check_cache_file(path)?;
    fastframe_file::write_with(path, fastframe_file::Access::Default, |file| {
        let mut writer = std::io::BufWriter::new(file);
        serde_json::to_writer(&mut writer, &cache).map_err(std::io::Error::other)?;
        writer.flush()
    })
}

/// Serialize one account snapshot at a time without stalling the command loop.
/// Retain only the newest waiting version of each complete file. Incremental
/// playlist pages have a separate writer because no page can be skipped.
#[derive(Default)]
pub(crate) struct Writer {
    running: tokio::task::JoinSet<std::io::Result<()>>,
    pending: std::collections::VecDeque<Pending>,
    readers: Option<tokio::sync::watch::Sender<()>>,
}

type Save = Box<dyn FnOnce(&std::path::Path) -> std::io::Result<()> + Send>;

struct Pending {
    path: std::path::PathBuf,
    save: Save,
    readers: Option<tokio::sync::watch::Sender<()>>,
}

impl Writer {
    pub fn busy(&self) -> bool {
        !self.running.is_empty()
    }

    pub async fn queue<T: Serialize + Send + 'static>(
        &mut self,
        path: std::path::PathBuf,
        cache: T,
    ) {
        let job = Pending {
            path,
            save: Box::new(move |path| write_file(path, cache)),
            readers: None,
        };
        if !self.busy() {
            self.start(job);
        } else if let Some(waiting) = self.pending.iter_mut().find(|p| p.path == job.path) {
            // Preserve readers already waiting for this position in the queue.
            waiting.save = job.save;
        } else {
            // Home, the library and Liked Songs each have one slot. Only
            // switching accounts without signing out can introduce more paths.
            if self.pending.len() == 3 {
                self.advance().await;
            }
            self.pending.push_back(job);
        }
    }

    fn start(&mut self, job: Pending) {
        self.readers = job.readers;
        self.running.spawn_blocking(move || (job.save)(&job.path));
    }

    /// join_next is cancellation safe when the command channel wins select.
    pub async fn advance(&mut self) {
        match self.running.join_next().await {
            Some(Ok(Err(e))) => log::warn!("unable to store account snapshot: {e}"),
            Some(Err(e)) => log::warn!("account snapshot worker failed: {e}"),
            _ => {}
        }
        if let Some(readers) = self.readers.take() {
            let _ = readers.send(());
        }
        if let Some(next) = self.pending.pop_front() {
            self.start(next);
        }
    }

    /// Wait only for saves already queued. More writes must not starve a
    /// reader. A purge drops the sender without a signal to cancel the read.
    pub fn after_writes(&mut self) -> impl Future<Output = bool> + Send + 'static {
        let wait = self.busy().then(|| {
            let tail = match self.pending.back_mut() {
                Some(job) => &mut job.readers,
                None => &mut self.readers,
            };
            tail.get_or_insert_with(|| tokio::sync::watch::Sender::new(()))
                .subscribe()
        });
        async move {
            match wait {
                Some(mut wait) => wait.changed().await.is_ok(),
                None => true,
            }
        }
    }

    pub async fn finish(&mut self) {
        while self.busy() {
            self.advance().await;
        }
    }

    pub async fn before_purge(&mut self) {
        // No need to serialize snapshots that would be deleted immediately.
        // A running blocking write cannot be aborted, so always join it.
        self.readers = None;
        self.pending.clear();
        self.finish().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::{Image, Playlist};

    fn root(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "spotifast-account-cache-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ))
    }

    #[tokio::test]
    async fn a_playlist_list_round_trips_for_its_account_only() {
        let root = root("round-trip");
        let path = root.join("library").join("listener.json");
        let playlists = vec![Playlist {
            id: "one".into(),
            uri: "spotify:playlist:one".into(),
            name: "Morning".into(),
            images: vec![Image {
                url: "https://i.scdn.co/image/one".into(),
                ..Image::default()
            }],
            snapshot_id: Some("snap".into()),
            ..Playlist::default()
        }];
        write(&path, Cache::new("listener".into(), playlists.clone()))
            .await
            .unwrap();
        assert_eq!(
            read::<Vec<Playlist>>(&path, "listener").await,
            Some(playlists)
        );
        assert_eq!(read::<Vec<Playlist>>(&path, "someone-else").await, None);
        assert!(!path.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn snapshots_keep_only_the_latest_pending_copy_and_release_readers_after_shutdown() {
        let root = root("latest");
        let mut writer = Writer::default();
        let path = root.join("library.json");
        assert!(writer.after_writes().await);
        writer.queue(path.clone(), 0).await;
        for revision in 1..=100 {
            writer.queue(path.clone(), revision).await;
        }
        writer.queue(root.join("home.json"), 42).await;
        assert_eq!(writer.pending.len(), 2);
        let mut read = std::pin::pin!(writer.after_writes());
        let other = writer.after_writes();
        tokio::select! {
            biased;
            _ = &mut read => panic!("read overtook a queued snapshot"),
            () = writer.advance() => {}
        }
        assert!(writer.busy());
        writer.finish().await;
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            assert_eq!(tokio::join!(read, other), (true, true));
        })
        .await
        .unwrap();
        assert_eq!(read_snapshot::<i32>(&path).await, Some(100));
        assert_eq!(
            read_snapshot::<i32>(&root.join("home.json")).await,
            Some(42)
        );
        assert!(!writer.busy());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn a_snapshot_reader_follows_replacements_without_waiting_for_new_files() {
        let root = root("reader");
        let mut writer = Writer::default();
        writer.queue(root.join("liked.json"), 1).await;
        let path = root.join("home.json");
        writer.queue(path.clone(), 2).await;
        let ready = writer.after_writes();
        writer.queue(path.clone(), 3).await;
        writer.queue(root.join("library.json"), 4).await;
        writer.advance().await;
        writer.advance().await;
        assert!(
            tokio::time::timeout(std::time::Duration::from_secs(2), ready)
                .await
                .unwrap()
        );
        assert!(writer.busy());
        assert_eq!(read_snapshot::<i32>(&path).await, Some(3));
        writer.finish().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn snapshot_purge_joins_the_running_write_and_drops_waiting_copies() {
        let root = root("purge");
        let mut writer = Writer::default();
        let path = root.join("library.json");
        writer.queue(path.clone(), 1).await;
        writer.queue(path.clone(), 2).await;
        writer.queue(root.join("home.json"), 3).await;
        let cancelled = writer.after_writes();
        writer.before_purge().await;
        assert!(!cancelled.await);
        assert_eq!(read_snapshot::<i32>(&path).await, Some(1));
        assert!(!root.join("home.json").exists());
        std::fs::remove_dir_all(&root).unwrap();
        writer.queue(path.clone(), 4).await;
        writer.finish().await;
        assert_eq!(read_snapshot::<i32>(&path).await, Some(4));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn snapshot_failure_does_not_stop_later_account_writes() {
        let root = root("failure");
        let mut writer = Writer::default();
        let blocked = root.join("blocked");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&blocked, b"sentinel").unwrap();
        writer.queue(blocked.join("unwritable.json"), 1).await;
        for i in 0..8 {
            writer.queue(root.join(format!("{i}.json")), i).await;
            assert!(writer.pending.len() <= 3);
        }
        writer.finish().await;
        for i in 0..8 {
            assert_eq!(
                read_snapshot::<i32>(&root.join(format!("{i}.json"))).await,
                Some(i)
            );
        }
        assert_eq!(std::fs::read(blocked).unwrap(), b"sentinel");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn failed_snapshot_serialization_preserves_the_previous_file() {
        struct Broken;
        impl Serialize for Broken {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("injected snapshot failure"))
            }
        }
        let root = root("failed-write");
        let path = root.join("snapshot.json");
        let previous = vec![23_u32; 8192];
        write_snapshot(&path, previous.clone()).await.unwrap();
        // Fail after enough output to have already flushed a full buffer.
        assert!(
            write_snapshot(&path, (vec![11_u8; 8192], Broken))
                .await
                .is_err()
        );
        assert_eq!(read_snapshot::<Vec<u32>>(&path).await.unwrap(), previous);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn corrupt_and_other_format_snapshots_are_ignored() {
        let root = root("ignored");
        std::fs::create_dir_all(&root).unwrap();
        let corrupt = root.join("corrupt.json");
        std::fs::write(&corrupt, b"{\"version\":1,\"account_id\":\"listener\",").unwrap();
        let newer = root.join("newer.json");
        std::fs::write(
            &newer,
            br#"{"version":99,"account_id":"listener","data":[]}"#,
        )
        .unwrap();
        assert_eq!(read::<Vec<Playlist>>(&corrupt, "listener").await, None);
        assert_eq!(read::<Vec<Playlist>>(&newer, "listener").await, None);
        assert_eq!(
            read::<Vec<Playlist>>(&root.join("missing.json"), "listener").await,
            None
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
