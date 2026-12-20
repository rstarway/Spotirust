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
    use std::io::Write;

    let path = path.to_owned();
    tokio::task::spawn_blocking(move || {
        crate::storage::check_cache_file(&path)?;
        fastframe_file::write_with(&path, fastframe_file::Access::Default, |file| {
            let mut writer = std::io::BufWriter::new(file);
            serde_json::to_writer(&mut writer, &cache).map_err(std::io::Error::other)?;
            writer.flush()
        })
    })
    .await
    .map_err(std::io::Error::other)?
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
