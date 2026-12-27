//! Derived data owned by a single artist page. Evicting the page drops the
//! positions and counters together with the source lists.

use crate::api::models::Album;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct ArtistView {
    liked: Option<LikedCount>,
    albums: Option<(&'static str, u64, usize)>,
    album_indices: Vec<usize>,
    previews: HashMap<String, Vec<Album>>,
    pub(crate) expanded_releases: bool,
    pub(crate) expanded_biography: bool,
    pub(crate) photo_index: usize,
    pub(crate) expanded_playlists: [bool; 3],
    pub(crate) discography_size: Option<(f32, usize)>,
}

struct LikedCount {
    revision: u64,
    scanned: usize,
    count: usize,
}

impl ArtistView {
    /// Appending a batch preserves the existing prefix. Edits and refreshed
    /// metadata can replace rows without changing the length of the list.
    pub(crate) fn liked_count<T>(
        &mut self,
        revision: u64,
        items: &[T],
        extends: impl FnOnce(u64) -> bool,
        matches: impl Fn(&T) -> bool,
    ) -> usize {
        let (start, previous) = match &self.liked {
            Some(old) if old.revision == revision && old.scanned == items.len() => {
                return old.count;
            }
            Some(old) if old.scanned <= items.len() && extends(old.revision) => {
                (old.scanned, old.count)
            }
            _ => (0, 0),
        };
        let count = previous + items[start..].iter().filter(|item| matches(item)).count();
        self.liked = Some(LikedCount {
            revision,
            scanned: items.len(),
            count,
        });
        count
    }

    /// Web pages may omit editions from the session. Keep those cards outside
    /// PagedList so they cannot shift the next Spotify offset.
    pub(crate) fn keep_preview(&mut self, groups: &str, rows: Vec<Album>) {
        self.previews.insert(groups.to_owned(), rows);
        self.albums = None;
    }

    /// Keep distinct editions even if their titles match. Rebuild only on
    /// data changes and prefer the catalog card when both sources have it.
    pub(crate) fn albums<'a>(
        &'a mut self,
        groups: &'static str,
        revision: u64,
        rows: &'a [Album],
    ) -> impl ExactSizeIterator<Item = &'a Album> + Clone + 'a {
        let key = (groups, revision, rows.len());
        if self.albums != Some(key) {
            let mut seen = HashSet::new();
            self.album_indices = rows
                .iter()
                .enumerate()
                .filter_map(|(i, a)| (a.id.is_empty() || seen.insert(a.id.as_str())).then_some(i))
                .collect();
            if let Some(extra) = self.previews.get_mut(groups) {
                extra.retain(|a| !seen.contains(a.id.as_str()));
                self.album_indices
                    .extend(rows.len()..rows.len() + extra.len());
            }
            self.albums = Some(key);
            let extra = self.previews.get(groups).map_or(&[][..], Vec::as_slice);
            self.album_indices.sort_by_key(|&i| {
                std::cmp::Reverse(release_at(rows, extra, i).release_date.as_deref())
            });
        }
        let extra = self.previews.get(groups).map_or(&[][..], Vec::as_slice);
        self.album_indices
            .iter()
            .map(move |&i| release_at(rows, extra, i))
    }
}

fn release_at<'a>(rows: &'a [Album], extra: &'a [Album], index: usize) -> &'a Album {
    rows.get(index)
        .unwrap_or_else(|| &extra[index - rows.len()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn menu_frames_reuse_the_count_and_appends_scan_only_new_likes() {
        let mut view = ArtistView::default();
        let songs = vec![true; 10_000];
        let visits = Cell::new(0);
        let matches = |liked: &bool| {
            visits.set(visits.get() + 1);
            *liked
        };
        for _ in 0..60 {
            assert_eq!(
                view.liked_count(1, &songs[..9900], |_| unreachable!(), matches),
                9900
            );
        }
        assert_eq!(visits.get(), 9900);
        assert_eq!(view.liked_count(2, &songs, |old| old == 1, matches), 10_000);
        assert_eq!(visits.get(), 10_000);
        let changed = vec![false; songs.len()];
        assert_eq!(view.liked_count(3, &changed, |_| false, matches), 0);
        assert_eq!(visits.get(), 20_000);
        assert_eq!(view.liked_count(4, &[true], |_| unreachable!(), matches), 1);
    }

    #[test]
    fn discography_rebuilds_on_filter_or_revision_changes() {
        let mut view = ArtistView::default();
        let card = |id: &str, year: &str| Album {
            id: id.into(),
            name: "Same title".into(),
            release_date: Some(year.into()),
            ..Default::default()
        };
        let rows = [card("a", "2005"), card("a", "2005"), card("A", "2015")];
        let ids = |view: &mut ArtistView, group, revision, rows: &[Album]| {
            view.albums(group, revision, rows)
                .map(|a| a.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&mut view, "album", 1, &rows), ["A", "a"]);
        let ptr = view.album_indices.as_ptr();
        assert_eq!(ids(&mut view, "album", 1, &rows), ["A", "a"]);
        assert_eq!(ptr, view.album_indices.as_ptr());
        let next = [card("B", "2020"), card("", "2006"), card("", "2006")];
        assert_eq!(ids(&mut view, "single", 1, &next), ["B", "", ""]);
        assert_eq!(ids(&mut view, "single", 2, &rows), ["A", "a"]);
        view.keep_preview("album", vec![card("R", "2025"), card("a", "2005")]);
        assert_eq!(ids(&mut view, "album", 1, &rows), ["R", "A", "a"]);
        assert_eq!(ids(&mut view, "single", 1, &rows), ["A", "a"]);
        let full = [card("R", "2025"), card("a", "2005"), card("A", "2015")];
        assert_eq!(ids(&mut view, "album", 2, &full), ["R", "A", "a"]);
        assert!(view.previews["album"].is_empty());
    }
}
