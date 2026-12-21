//! Album art: fetched once, kept on disk, and drawn from a copy scaled to
//! the pixels each cover covers. A local file's cover is read from the file
//! itself (see [`crate::local_tags`]).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use egui::load::{
    Bytes, BytesLoadResult, BytesLoader, BytesPoll, ImageLoadResult, ImageLoader, ImagePoll,
    LoadError, SizeHint,
};
use sha1::{Digest, Sha1};

use crate::http::Http;

mod media_file;
use media_file::{Lookup, MediaFile};

/// Maximum artwork bytes held in memory.
///
/// Time-based eviction does not work here: after creating a texture, egui no
/// longer requests its source bytes. Visible images were therefore evicted and
/// reloaded every two and a half minutes (#129).
///
/// Size-based eviction keeps visible images stable.
///
/// It counts the textures of painted covers, which are on the GPU, and the
/// encoded bytes of covers still waiting to be painted. A card's cover is
/// scaled to the 192 or so pixels it covers and holds about 200 KB, so a page
/// of cards stays well inside it.
const HELD_BYTES: usize = 20 * 1024 * 1024;
const MAX_ART_BYTES: usize = 4 * 1024 * 1024;
// A burst of scrolling must not create one future for every row passed.
// Leave capacity for visible covers even when speculative reads are full.
const MAX_ART_JOBS: usize = 48;
const VISIBLE_RESERVE: usize = 16;
const MAX_ART_DOWNLOADS: usize = 6;
// Check the real cache budget again after a burst of new allocations.
// The counter tracks traffic only, including bytes since released.
const ART_RECHECK_BYTES: usize = 4 * 1024 * 1024;

/// How long another copy of the same artwork goes on being painted without
/// a copy of a cover before that copy is let go: a panel being resized leaves
/// a copy behind at each step. It is measured from the artwork's latest
/// paint, not the clock, so copies painted together stay together however
/// long the window then sits idle.
const SUPERSEDED: Duration = Duration::from_secs(5);

/// How covers are sampled. Each is scaled to the pixels it covers before it
/// reaches the GPU, but sizes come in steps and a cover can be drawn smaller
/// for a moment, from a larger copy standing in while its own is made; a
/// plain linear filter then skips texels, so edges stair-step and fine detail
/// turns to grain. Mipmaps let the GPU read a prefiltered level instead.
/// Every painter of a cover must use these same options: egui keys its
/// textures by URI and options, so a second set would upload the cover twice.
pub const COVER_TEXTURE: egui::TextureOptions =
    egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));

/// Estimate the allocation retained after dropping the decoded cover.
fn texture_bytes(width: usize, height: usize, dx12: bool) -> usize {
    let rgba = width.saturating_mul(height).saturating_mul(4);
    if dx12 {
        // egui-wgpu uploads one RGBA8 level. wgpu-hal also creates a sampler
        // index buffer per bind group. Both use default D3D12 placement.
        const PLACEMENT: usize = 64 * 1024;
        rgba.div_ceil(PLACEMENT)
            .saturating_mul(PLACEMENT)
            .saturating_add(PLACEMENT)
    } else {
        // OpenGL generates a mip chain, about a third of the base level.
        rgba.saturating_add(rgba / 3)
    }
}

/// The side, in pixels, of the copy of a cover drawn `pixels` wide: the next
/// step of 32 up, so a panel being resized makes a few copies rather than one
/// per pixel.
pub fn cover_pixels(pixels: f32) -> u32 {
    let pixels = pixels.ceil().max(1.0) as u32;
    pixels.div_ceil(32) * 32
}

/// The URI of `url`'s artwork scaled to `pixels` on its longer side. The
/// suffix is a URL fragment, so it never reaches the server; [`CoverScaler`]
/// answers for it.
pub fn scaled_uri(url: &str, pixels: u32) -> String {
    format!("{url}{SCALED}{pixels}")
}

const SCALED: &str = "#spotifast-px=";

/// The artwork URL and pixel size in a [`scaled_uri`].
fn parse_scaled(uri: &str) -> Option<(&str, u32)> {
    let (url, pixels) = uri.rsplit_once(SCALED)?;
    let pixels = pixels.parse().ok().filter(|pixels| *pixels > 0)?;
    is_art(url).then_some((url, pixels))
}

/// Lets go of the decoded copy of `url` that egui's image loaders keep in
/// system memory after its texture is on the GPU. egui keeps the texture,
/// and asks for the image again only if it needs another texture of it;
/// the bytes then come back from the disk cache, off the UI thread.
///
/// Only the image loaders forget: egui's own `reduce_texture_memory` would
/// also forget the bytes loader's entry, and with it the size the artwork
/// budget evicts by, leaving the texture held for good.
pub fn forget_decoded(ctx: &egui::Context, url: &str) {
    for loader in ctx.loaders().image.lock().iter() {
        loader.forget(url);
    }
}

/// What this loader answers for: artwork fetched over the network, and the
/// cover embedded in a local file. egui offers it every URI, and any other
/// belongs to another loader.
fn is_art(uri: &str) -> bool {
    uri.starts_with("https://")
        || uri.starts_with("http://")
        || uri.starts_with(crate::local_tags::ART_SCHEME)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArtUse {
    MediaFile,
    Display,
}

enum Entry {
    Pending(ArtUse),
    Ready {
        bytes: Option<Arc<[u8]>>,
        last_used: Instant,
        /// The source bytes still held.
        retained: usize,
    },
    Failed(String),
}

/// A copy of an artwork on the GPU: the video memory it holds, and when it
/// was last painted.
struct PaintedCopy {
    bytes: usize,
    painted: Instant,
    /// The requested and actual long sides of a scaled cover. A smaller
    /// result means the decoder already returned the full source image.
    size: Option<(u32, u32)>,
}

struct Inner {
    repaint: Repaint,
    media: Mutex<MediaFile>,
    entries: Mutex<HashMap<String, Entry>>,
    /// The scaled copies of each artwork on the GPU, by artwork URL and
    /// copy URI. Kept apart from `entries`, which drops an artwork's entry
    /// to reload its bytes, so a texture is never forgotten while it is
    /// still held.
    textures: Mutex<HashMap<String, HashMap<String, PaintedCopy>>>,
    /// Only live readers/writers keep a generation alive. Removing a token
    /// invalidates every outstanding copy without a permanent tombstone.
    discards: Mutex<HashMap<String, Arc<()>>>,
    // A window can request dozens of covers in its first frame. Limit only
    // artwork disk reads, leaving the shared runtime free for other work.
    reads: Arc<tokio::sync::Semaphore>,
    jobs: Arc<tokio::sync::Semaphore>,
    downloads: Arc<tokio::sync::Semaphore>,
    hidden: AtomicBool,
    dx12_textures: AtomicBool,
    epoch: AtomicU64,
    added_bytes: AtomicUsize,
    http: Http,
    runtime: tokio::runtime::Handle,
    cache_dir: PathBuf,
    /// Local files found to hold no cover, so they are not read again.
    coverless: Mutex<HashSet<String>>,
}

#[derive(Clone)]
pub struct ArtLoader {
    inner: Arc<Inner>,
}

/// A context owns its image loaders. Giving the loader a strong reference
/// back to the shell's attached context would form a cycle.
#[derive(Clone, Default)]
struct Repaint(Option<Weak<fastframe_shell::Waker>>);

impl Repaint {
    fn callback(&self, ctx: &egui::Context) -> impl Fn() + Send + 'static {
        // Standalone loaders used without a shell have a single context.
        let direct = self.0.is_none().then(|| ctx.clone());
        let shell = self.0.clone();
        move || {
            if let Some(ctx) = &direct {
                ctx.request_repaint();
            } else if let Some(waker) = shell.as_ref().and_then(Weak::upgrade) {
                waker.wake();
            }
        }
    }
}

impl ArtLoader {
    pub fn new(http: impl Into<Http>, runtime: tokio::runtime::Handle, cache_dir: PathBuf) -> Self {
        Self::new_with_waker(http, runtime, cache_dir, None)
    }

    pub(crate) fn new_with_waker(
        http: impl Into<Http>,
        runtime: tokio::runtime::Handle,
        cache_dir: PathBuf,
        waker: Option<&Arc<fastframe_shell::Waker>>,
    ) -> Self {
        let _ = std::fs::create_dir_all(&cache_dir);
        Self {
            inner: Arc::new(Inner {
                repaint: Repaint(waker.map(Arc::downgrade)),
                media: Mutex::default(),
                entries: Mutex::new(HashMap::new()),
                textures: Mutex::new(HashMap::new()),
                discards: Mutex::new(HashMap::new()),
                reads: Arc::new(tokio::sync::Semaphore::new(2)),
                jobs: Arc::new(tokio::sync::Semaphore::new(MAX_ART_JOBS)),
                downloads: Arc::new(tokio::sync::Semaphore::new(MAX_ART_DOWNLOADS)),
                hidden: AtomicBool::new(false),
                dx12_textures: AtomicBool::new(false),
                epoch: AtomicU64::new(0),
                added_bytes: AtomicUsize::new(0),
                http: http.into(),
                runtime,
                cache_dir,
                coverless: Mutex::new(HashSet::new()),
            }),
        }
    }

    /// The image loader that scales this loader's artwork for painting.
    pub fn scaler(&self) -> CoverScaler {
        CoverScaler {
            repaint: self.inner.repaint.clone(),
            ..CoverScaler::new(self.inner.runtime.clone())
        }
    }

    /// Bytes for `url`, from memory, disk, or the network.
    pub async fn fetch(&self, url: &str) -> Result<Arc<[u8]>, String> {
        self.inner.fetch(url).await
    }

    /// Whether `url` names a local file already read and found to hold no
    /// cover, so the placeholder shows without asking again.
    pub fn is_coverless(&self, url: &str) -> bool {
        self.inner
            .coverless
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains(url)
    }

    /// Whether artwork has finished loading from disk or the network.
    pub fn is_ready(&self, url: &str) -> bool {
        matches!(
            self.inner
                .entries
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .get(url),
            Some(Entry::Ready { .. })
        )
    }

    /// Marks artwork as visible so size-based eviction keeps it stable.
    pub fn touch(&self, url: &str) {
        if let Some(Entry::Ready { last_used, .. }) = self
            .inner
            .entries
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get_mut(url)
        {
            *last_used = Instant::now();
        }
    }

    /// Retry failed loads and free the least recently used images and sizes.
    pub fn evict(&self, ctx: &egui::Context) {
        self.trim(ctx, true, None);
    }

    /// Between periodic sweeps only scan after a burst of new allocations.
    pub(crate) fn trim(&self, ctx: &egui::Context, periodic: bool, visible_since: Option<Instant>) {
        if !periodic && self.inner.added_bytes.load(Ordering::Relaxed) < ART_RECHECK_BYTES {
            return;
        }
        self.inner.added_bytes.store(0, Ordering::Relaxed);
        self.inner.prune_generations();
        let retired = {
            let mut entries = self.inner.entries.lock().unwrap_or_else(|p| p.into_inner());
            let mut textures = self
                .inner
                .textures
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            let mut retired = superseded(&mut textures, visible_since);
            if periodic {
                entries.retain(|_, entry| !matches!(entry, Entry::Failed(_)));
            }
            trim_artwork(
                &mut entries,
                &mut textures,
                periodic,
                visible_since,
                &mut retired,
            );
            retired
        };
        // The source may already be loading again for a different size.
        // Release only the retired GPU handles, outside both cache locks.
        if !retired.is_empty() {
            for loader in ctx.loaders().texture.lock().iter() {
                for uri in &retired {
                    loader.forget(uri);
                }
            }
        }
    }

    /// Return only a finished file to native media controls. The first
    /// lookup and all writes run off the UI thread. The UI can change its
    /// metering decision while the lookup is in flight.
    pub(crate) fn media_file(
        &self,
        ctx: &egui::Context,
        url: &str,
        allow_fetch: impl FnOnce() -> bool,
    ) -> Option<PathBuf> {
        let lookup = self.inner.media().lookup(url);
        match lookup {
            Lookup::Ready(path) => return Some(path),
            Lookup::Probe(key) => {
                let loader = self.clone();
                let repaint = self.inner.repaint.callback(ctx);
                self.inner.runtime.spawn_blocking(move || {
                    let path = loader.cached_file(&key);
                    let wake = loader.inner.media().finish(&key, path);
                    if wake {
                        repaint();
                    }
                });
            }
            Lookup::Missing => {
                if allow_fetch() {
                    self.prefetch_for(ctx, url, ArtUse::MediaFile);
                }
            }
            Lookup::Pending => {}
        }
        None
    }

    /// Blocking metadata probe. A staged file is never visible here.
    pub fn cached_file(&self, url: &str) -> Option<PathBuf> {
        let path = self.inner.cache_path(url);
        std::fs::metadata(&path)
            .is_ok_and(|meta| meta.is_file() && (1..=MAX_ART_BYTES as u64).contains(&meta.len()))
            .then_some(path)
    }

    /// Fetch bytes for an upcoming row. Returns true only for a new job.
    pub fn prefetch(&self, ctx: &egui::Context, url: &str) -> bool {
        self.prefetch_for(ctx, url, ArtUse::Display)
    }

    fn prefetch_for(&self, ctx: &egui::Context, url: &str, purpose: ArtUse) -> bool {
        if !is_art(url) {
            return false;
        }
        let mut entries = self.inner.entries.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(entry) = entries.get_mut(url) {
            if purpose == ArtUse::Display
                && let Entry::Pending(interest) = entry
            {
                *interest = ArtUse::Display;
            }
            return false;
        }
        if self.inner.jobs.available_permits() <= VISIBLE_RESERVE {
            return false;
        }
        let Ok(job) = self.inner.jobs.clone().try_acquire_owned() else {
            return false;
        };
        entries.insert(url.to_string(), Entry::Pending(purpose));
        let epoch = self.inner.epoch.load(Ordering::Acquire);
        drop(entries);
        self.inner.start(
            self.inner.repaint.callback(ctx),
            url.to_string(),
            job,
            epoch,
        );
        true
    }

    /// Forgets `url`'s artwork in memory and on disk, so the next request
    /// downloads it again: for bytes that turned out not to decode. An entry
    /// whose bytes are already gone, its copies on the GPU, stays, so the
    /// copies are still counted against the budget.
    pub fn discard(&self, url: &str) {
        let mut discards = self
            .inner
            .discards
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        discards.remove(url);
        let mut entries = self.inner.entries.lock().unwrap_or_else(|p| p.into_inner());
        if !matches!(entries.get(url), Some(Entry::Ready { bytes: None, .. })) {
            entries.remove(url);
        }
        drop(entries);
        if crate::storage::reject_link(&self.inner.cache_dir).is_ok() {
            let _ = std::fs::remove_file(self.inner.cache_path(url));
        }
        self.inner.media().discard(url);
    }

    /// The colours of `url`'s cover, as [`art_palette`] reads them. Bytes
    /// that do not decode are discarded first, so the next read downloads
    /// the cover again rather than reading the same bytes.
    pub async fn palette(&self, url: &str) -> Result<Vec<[u8; 3]>, String> {
        let bytes = self.fetch(url).await?;
        let (art, url) = (self.clone(), url.to_string());
        tokio::task::spawn_blocking(move || {
            let palette = art_palette(&bytes);
            if palette.is_err() {
                art.discard(&url);
            }
            palette
        })
        .await
        .unwrap_or_else(|error| Err(error.to_string()))
    }

    /// Drops the held source bytes once egui has made a texture. The disk
    /// cache remains for later reloads. Answers whether any bytes were still
    /// held, which is true once per load: the frame the texture first
    /// appeared.
    pub fn release_bytes(&self, url: &str) -> bool {
        self.inner.drop_bytes(url)
    }

    /// Select the allocation estimate for the newly attached window.
    /// The renderer can change after a failed Direct3D initialization.
    #[cfg(windows)]
    pub fn set_dx12_textures(&self, enabled: bool) {
        self.inner.dx12_textures.store(enabled, Ordering::Relaxed);
    }

    /// Records that the copy at `uri` of `url`'s artwork was painted, and
    /// answers whether this is the first time: the frame egui made its
    /// texture, and its decoded copy can be let go of. Covers are painted
    /// every frame, so a copy already known costs no allocation.
    pub fn note_texture(&self, url: &str, uri: &str, width: usize, height: usize) -> bool {
        let now = Instant::now();
        let mut textures = self
            .inner
            .textures
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if let Some(copy) = textures.get_mut(url).and_then(|copies| copies.get_mut(uri)) {
            copy.painted = now;
            return false;
        }
        let bytes = texture_bytes(
            width,
            height,
            self.inner.dx12_textures.load(Ordering::Relaxed),
        );
        self.inner.added_bytes.fetch_add(bytes, Ordering::Relaxed);
        textures.entry(url.to_string()).or_default().insert(
            uri.to_string(),
            PaintedCopy {
                bytes,
                painted: now,
                size: parse_scaled(uri).map(|(_, requested)| (requested, width.max(height) as u32)),
            },
        );
        true
    }

    #[cfg(all(windows, feature = "demo"))]
    pub(crate) fn probe_art_bytes(&self) -> (usize, usize, usize) {
        let entries = self.inner.entries.lock().unwrap_or_else(|p| p.into_inner());
        let mut pending = 0;
        let mut encoded = 0;
        for entry in entries.values() {
            match entry {
                Entry::Pending(_) => pending += 1,
                Entry::Ready { retained, .. } => encoded += *retained,
                Entry::Failed(_) => {}
            }
        }
        drop(entries);
        let textures = self
            .inner
            .textures
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let scaled = textures
            .values()
            .flat_map(|copies| copies.values())
            .map(|copy| copy.bytes)
            .sum();
        (pending, encoded, scaled)
    }

    /// The media controls need disk files, not retained encoded images.
    /// Keep pending work so reopening can join an existing download.
    pub(crate) fn window_gone(&self) {
        self.inner.hidden.store(true, Ordering::Release);
        self.inner.added_bytes.store(0, Ordering::Relaxed);
        self.inner.prune_generations();
        let mut entries = self.inner.entries.lock().unwrap_or_else(|p| p.into_inner());
        entries.retain(|_, entry| matches!(entry, Entry::Pending(_)));
        entries.shrink_to_fit();
        drop(entries);
        *self
            .inner
            .textures
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = HashMap::new();
    }

    /// Forgets which copies are on the GPU, for a new window whose egui
    /// holds none of them yet: each is then let go of as it is made again.
    pub fn forget_textures(&self) {
        self.inner.hidden.store(false, Ordering::Release);
        self.inner.prune_generations();
        // A Ready marker without source bytes only makes sense while its
        // texture belongs to a live window. Keep pending loads intact.
        self.inner
            .entries
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|_, entry| {
                matches!(
                    entry,
                    Entry::Pending(_) | Entry::Ready { bytes: Some(_), .. }
                )
            });
        self.inner
            .textures
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
    }

    /// Match an exact size or a full-resolution copy before asking for
    /// another decode. A copy as large as requested might still be scaled.
    pub(crate) fn cached_scaled_uri(&self, url: &str, pixels: u32) -> Option<String> {
        let textures = self
            .inner
            .textures
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        textures.get(url)?.iter().find_map(|(uri, copy)| {
            let (requested, actual) = copy.size?;
            (requested == pixels || (actual < requested && actual <= pixels)).then(|| uri.clone())
        })
    }

    /// The copy of `url`'s artwork already on the GPU that best stands in
    /// for one `pixels` wide, while that one is made: a cover changing size,
    /// or one whose bytes are coming back from the disk for another size,
    /// shows its last picture instead of the placeholder.
    pub fn nearest_copy(&self, url: &str, pixels: u32) -> Option<String> {
        let textures = self
            .inner
            .textures
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        nearest(textures.get(url)?.keys().map(String::as_str), pixels).map(str::to_string)
    }

    /// Whether a copy of `url`'s artwork is on the GPU.
    pub fn has_copy(&self, url: &str) -> bool {
        self.inner
            .textures
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(url)
            .is_some_and(|copies| !copies.is_empty())
    }

    pub fn clear_disk_cache(&self) -> std::io::Result<u64> {
        crate::storage::reject_link(&self.inner.cache_dir)?;
        self.inner.media().clear();
        let mut removed = 0;
        for entry in std::fs::read_dir(&self.inner.cache_dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                let size = match entry.metadata() {
                    Ok(metadata) if crate::storage::is_link(&metadata) => continue,
                    Ok(metadata) => metadata.len(),
                    // A concurrent writer may already have renamed its .part file.
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                };
                match std::fs::remove_file(entry.path()) {
                    Ok(()) => removed += size,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(removed)
    }
}

/// Keep every size used together in the last frame. During a resize, keep
/// the most recent unused size for a reversal and retire intermediate steps.
/// Without a visible copy, only the relative paint times establish staleness.
fn superseded(
    textures: &mut HashMap<String, HashMap<String, PaintedCopy>>,
    visible_since: Option<Instant>,
) -> Vec<String> {
    let mut letting_go = Vec::new();
    for copies in textures.values_mut() {
        if copies.len() < 2 {
            continue;
        }
        let Some(latest) = copies.values().map(|copy| copy.painted).max() else {
            continue;
        };
        let frame = visible_since.filter(|&start| latest >= start);
        let previous = frame.and_then(|start| {
            copies
                .values()
                .filter(|copy| copy.size.is_some() && copy.painted < start)
                .map(|copy| copy.painted)
                .max()
        });
        let retired = copies.extract_if(|_, copy| {
            if frame.is_some_and(|start| copy.painted >= start) {
                return false;
            }
            latest.duration_since(copy.painted) >= SUPERSEDED
                || (copy.size.is_some() && previous.is_some_and(|at| copy.painted < at))
        });
        letting_go.extend(retired.map(|(uri, _)| uri));
    }
    letting_go
}

/// Of the scaled copies at `uris`, the smallest at least `pixels` wide, so
/// no detail is missing, or else the largest there is.
fn nearest<'a>(uris: impl Iterator<Item = &'a str>, pixels: u32) -> Option<&'a str> {
    uris.filter_map(|uri| Some((parse_scaled(uri)?.1, uri)))
        .min_by_key(|&(size, _)| {
            if size >= pixels {
                (false, size)
            } else {
                (true, u32::MAX - size)
            }
        })
        .map(|(_, uri)| uri)
}

/// Budget source bytes and individual texture sizes separately. A title
/// row and a header can use the same URL while a resize leaves many old
/// sizes behind. Pending or failed reads must not hide those allocations.
fn trim_artwork(
    entries: &mut HashMap<String, Entry>,
    textures: &mut HashMap<String, HashMap<String, PaintedCopy>>,
    periodic: bool,
    visible_since: Option<Instant>,
    retired: &mut Vec<String>,
) {
    let mut budget = HELD_BYTES;
    let mut held = Vec::with_capacity(entries.len().max(textures.len()));
    let now = Instant::now();
    let fresh = |at| !periodic && now.saturating_duration_since(at) < Duration::from_millis(250);
    for (url, entry) in entries.iter() {
        let Entry::Ready {
            retained,
            last_used,
            ..
        } = entry
        else {
            continue;
        };
        if *retained == 0 && textures.contains_key(url) {
            continue;
        }
        // Give a newly arrived source a chance to reach the decoder.
        if fresh(*last_used) || visible_since.is_some_and(|start| *last_used >= start) {
            budget = budget.saturating_sub(*retained);
        } else {
            held.push(((url, None), *last_used, *retained));
        }
    }
    for (url, copies) in textures.iter() {
        for (uri, copy) in copies {
            // Without a frame boundary (manual cleanup), touch() records
            // when a single copy was last requested.
            let used = match entries.get(url) {
                Some(Entry::Ready { last_used, .. })
                    if visible_since.is_none() && copies.len() == 1 =>
                {
                    *last_used
                }
                _ => copy.painted,
            };
            let visible = visible_since.map_or_else(|| fresh(used), |start| copy.painted >= start);
            if visible {
                budget = budget.saturating_sub(copy.bytes);
            } else {
                held.push(((url, Some(uri)), used, copy.bytes));
            }
        }
    }
    // Own only the keys selected for eviction before mutating either map.
    let remove: Vec<_> = over_budget(held, budget)
        .into_iter()
        .map(|(url, uri)| (url.clone(), uri.cloned()))
        .collect();
    for (url, uri) in remove {
        let Some(uri) = uri else {
            entries.remove(&url);
            continue;
        };
        if let Some(copies) = textures.get_mut(&url) {
            copies.remove(&uri);
            retired.push(uri);
            if copies.is_empty() {
                textures.remove(&url);
                if matches!(entries.get(&url), Some(Entry::Ready { bytes: None, .. })) {
                    entries.remove(&url);
                }
            }
        }
    }
}

/// Return the oldest keys until the remaining items fit both limits.
fn over_budget<K>(mut held: Vec<(K, Instant, usize)>, budget: usize) -> Vec<K> {
    let overflow = held.len().saturating_sub(2048);
    let mut total: usize = held.iter().map(|(_, _, bytes)| bytes).sum();
    if total <= budget && overflow == 0 {
        return Vec::new();
    }
    held.sort_unstable_by_key(|(_, last_used, _)| *last_used);
    let mut letting_go = Vec::new();
    for (url, _, bytes) in held {
        if total <= budget && letting_go.len() >= overflow {
            break;
        }
        total = total.saturating_sub(bytes);
        letting_go.push(url);
    }
    letting_go
}

/// Disk entries obey the same byte limit as HTTP bodies, including files
/// that grow after the metadata check.
fn read_cached_art(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    if size == 0 || size > MAX_ART_BYTES as u64 {
        return None;
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(MAX_ART_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= MAX_ART_BYTES).then_some(bytes)
}

impl Inner {
    fn media(&self) -> std::sync::MutexGuard<'_, MediaFile> {
        self.media.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn cache_path(&self, url: &str) -> PathBuf {
        let digest = Sha1::digest(url.as_bytes());
        let mut name = String::with_capacity(40);
        for byte in digest {
            use std::fmt::Write;
            let _ = write!(name, "{byte:02x}");
        }
        self.cache_dir.join(name)
    }

    async fn fetch(self: &Arc<Self>, url: &str) -> Result<Arc<[u8]>, String> {
        self.fetch_generation(url, self.discarded(url)).await
    }

    async fn fetch_generation(
        self: &Arc<Self>,
        url: &str,
        discarded: Arc<()>,
    ) -> Result<Arc<[u8]>, String> {
        if let Some(Entry::Ready {
            bytes: Some(bytes), ..
        }) = self
            .entries
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(url)
        {
            return Ok(Arc::clone(bytes));
        }
        let path = self.cache_path(url);
        if let Some(file) = crate::local_tags::art_path(url) {
            return self.read_local(url, file, discarded).await;
        }
        let permit = self
            .reads
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| e.to_string())?;
        let cached = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            read_cached_art(&path)
        })
        .await
        .ok()
        .flatten();
        let bytes: Arc<[u8]> = match cached {
            Some(bytes) if !bytes.is_empty() => Arc::from(bytes),
            _ => {
                // Carry the permit through the disk write so a slow drive
                // cannot accumulate an unbounded queue of response bodies.
                let download = self
                    .downloads
                    .clone()
                    .acquire_owned()
                    .await
                    .map_err(|e| e.to_string())?;
                if !self.is_current(url, &discarded) {
                    return Err("artwork request was cleared".to_owned());
                }
                let mut response = self
                    .http
                    .client()?
                    .get(url)
                    .send()
                    .await
                    .map_err(|error| error.to_string())?;
                if !response.status().is_success() {
                    return Err(format!("artwork request failed: {}", response.status()));
                }
                // Refuse oversized artwork as it arrives, not once it is all
                // in memory.
                if response
                    .content_length()
                    .is_some_and(|length| length > MAX_ART_BYTES as u64)
                {
                    return Err("artwork is too large".to_string());
                }
                let mut bytes = Vec::new();
                while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
                    if bytes.len() + chunk.len() > MAX_ART_BYTES {
                        return Err("artwork is too large".to_string());
                    }
                    bytes.extend_from_slice(&chunk);
                }
                // The loader and file worker share one immutable payload.
                let bytes: Arc<[u8]> = Arc::from(bytes.as_ref());
                let inner = Arc::clone(self);
                let url = url.to_string();
                let payload = Arc::clone(&bytes);
                self.runtime.spawn_blocking(move || {
                    let _download = download;
                    inner.write_cache(&url, &payload, discarded);
                });
                bytes
            }
        };
        Ok(bytes)
    }

    /// The cover embedded in the local file `file`, read afresh each time
    /// so a changed cover shows, and copied to the disk cache at `cache`
    /// for the desktop media controls, which want a picture file.
    async fn read_local(
        self: &Arc<Self>,
        url: &str,
        file: PathBuf,
        discarded: Arc<()>,
    ) -> Result<Arc<[u8]>, String> {
        let permit = self
            .reads
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| e.to_string())?;
        let picture = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            crate::local_tags::picture(&file)
        })
        .await
        .ok()
        .flatten()
        .filter(|bytes| !bytes.is_empty() && bytes.len() <= MAX_ART_BYTES);
        let Some(picture) = picture else {
            let mut absent = self.coverless.lock().unwrap_or_else(|p| p.into_inner());
            if absent.len() >= 4096 {
                absent.clear();
            }
            absent.insert(url.to_string());
            return Err("the local file holds no cover".to_string());
        };
        let bytes: Arc<[u8]> = Arc::from(picture);
        let payload = Arc::clone(&bytes);
        let inner = self.clone();
        let url = url.to_owned();
        self.runtime
            .spawn_blocking(move || inner.write_cache(&url, &payload, discarded));
        Ok(bytes)
    }

    fn is_current(&self, url: &str, generation: &Arc<()>) -> bool {
        self.discards
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(url)
            .is_some_and(|current| Arc::ptr_eq(current, generation))
    }

    fn start(
        self: &Arc<Self>,
        repaint: impl Fn() + Send + 'static,
        url: String,
        job: tokio::sync::OwnedSemaphorePermit,
        epoch: u64,
    ) {
        let loader = Arc::clone(self);
        self.runtime.spawn(async move {
            // Read here, not on the UI thread: a discard holds this lock
            // while it deletes the cache file. One that finished before
            // this read has deleted it, so the load cannot bring it back.
            let discarded = loader.discarded(&url);
            if loader.epoch.load(Ordering::Acquire) != epoch {
                drop(job);
                repaint();
                return;
            }
            let result = loader.fetch_generation(&url, discarded.clone()).await;
            let entry = match result {
                Ok(bytes) => Entry::Ready {
                    retained: bytes.len(),
                    bytes: Some(bytes),
                    last_used: Instant::now(),
                },
                Err(error) => Entry::Failed(error),
            };
            loader.settle(url, entry, discarded);
            // Any visible rows we deferred can start on that repaint.
            drop(job);
            repaint();
        });
    }

    /// Records how a load ended, unless its artwork was discarded after
    /// `discarded` was read: then the load may hold the bytes that were
    /// found not to decode, and the next request starts afresh.
    fn settle(&self, url: String, entry: Entry, discarded: Arc<()>) {
        // Held through the insertion, so a discard cannot slip in between.
        let discards = self.discards.lock().unwrap_or_else(|p| p.into_inner());
        if discards
            .get(&url)
            .is_some_and(|current| Arc::ptr_eq(current, &discarded))
        {
            let mut entries = self.entries.lock().unwrap_or_else(|p| p.into_inner());
            // Only the writer needs the payload. A row joining the request
            // promotes it to Display under this same lock before we settle.
            if matches!(entries.get(&url), Some(Entry::Pending(ArtUse::MediaFile)))
                && matches!(entry, Entry::Ready { .. })
            {
                self.media().await_write(&url, &discarded);
                entries.remove(&url);
                return;
            }
            if self.hidden.load(Ordering::Acquire) {
                // In the tray, only remember the latest result (also suppresses
                // repeated SMTC downloads while its disk write is completing).
                entries.retain(|_, entry| matches!(entry, Entry::Pending(_)));
                let entry = match entry {
                    Entry::Ready { last_used, .. } => Entry::Ready {
                        bytes: None,
                        retained: 0,
                        last_used,
                    },
                    other => other,
                };
                entries.insert(url, entry);
            } else {
                if let Entry::Ready { retained, .. } = &entry {
                    self.added_bytes.fetch_add(*retained, Ordering::Relaxed);
                }
                entries.insert(url, entry);
            }
        }
    }

    fn discarded(&self, url: &str) -> Arc<()> {
        self.discards
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .entry(url.to_owned())
            .or_default()
            .clone()
    }

    fn prune_generations(&self) {
        // A writer holds this lock across the final rename. Frame and
        // window maintenance can leave retired tokens for the next sweep.
        let mut generations = match self.discards.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return,
            Err(std::sync::TryLockError::Poisoned(error)) => error.into_inner(),
        };
        generations.retain(|_, token| Arc::strong_count(token) > 1);
    }

    /// Writes downloaded artwork to the disk cache, a temporary file of its
    /// own renamed into place, unless it was discarded after `discarded` was
    /// read: then the bytes were found not to decode and must not come back.
    fn write_cache(&self, url: &str, payload: &[u8], discarded: Arc<()>) {
        if !payload.is_empty()
            && let Some(temporary) = self.stage_cache(url, payload)
        {
            self.publish_cache(url, &temporary, discarded);
        }
    }

    /// Writes `payload` to a temporary file beside `url`'s cache file, one
    /// no other write shares, so a write found stale never removes or
    /// replaces another's bytes.
    fn stage_cache(&self, url: &str, payload: &[u8]) -> Option<PathBuf> {
        static WRITES: AtomicU64 = AtomicU64::new(0);
        let write = WRITES.fetch_add(1, Ordering::Relaxed);
        let temporary = self
            .cache_path(url)
            .with_extension(format!("{}-{write}.part", std::process::id()));
        use std::io::Write;
        crate::storage::reject_link(&self.cache_dir).ok()?;
        let mut file = std::fs::File::create_new(&temporary).ok()?;
        if file.write_all(payload).is_err() {
            drop(file);
            let _ = std::fs::remove_file(&temporary);
            return None;
        }
        Some(temporary)
    }

    /// Renames `temporary` into place as `url`'s cache file unless the
    /// artwork was discarded after `discarded` was read. A stale write, or
    /// one that cannot replace the cache file, removes its own file.
    fn publish_cache(&self, url: &str, temporary: &Path, discarded: Arc<()>) {
        if crate::storage::reject_link(&self.cache_dir).is_err() {
            return;
        }
        let path = self.cache_path(url);
        let discards = self.discards.lock().unwrap_or_else(|p| p.into_inner());
        if !discards
            .get(url)
            .is_some_and(|current| Arc::ptr_eq(current, &discarded))
            || std::fs::rename(temporary, &path).is_err()
        {
            let _ = std::fs::remove_file(temporary);
            return;
        }
        let wake = self.media().published(url, &path);
        drop(discards);
        if wake && let Some(waker) = self.repaint.0.as_ref().and_then(Weak::upgrade) {
            waker.wake();
        }
    }

    fn drop_bytes(&self, url: &str) -> bool {
        if let Some(Entry::Ready {
            bytes, retained, ..
        }) = self
            .entries
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get_mut(url)
            && let Some(held) = bytes.take()
        {
            *retained = retained.saturating_sub(held.len());
            return true;
        }
        false
    }
}

impl BytesLoader for ArtLoader {
    fn id(&self) -> &'static str {
        "spotifast::ArtLoader"
    }

    fn load(&self, ctx: &egui::Context, uri: &str) -> BytesLoadResult {
        if !is_art(uri) {
            return Err(LoadError::NotSupported);
        }
        let mut entries = self.inner.entries.lock().unwrap_or_else(|p| p.into_inner());
        match entries.get_mut(uri) {
            Some(Entry::Ready {
                bytes: Some(bytes),
                last_used,
                ..
            }) => {
                *last_used = Instant::now();
                Ok(BytesPoll::Ready {
                    size: None,
                    bytes: Bytes::Shared(Arc::clone(bytes)),
                    mime: None,
                })
            }
            Some(Entry::Pending(interest)) => {
                *interest = ArtUse::Display;
                Ok(BytesPoll::Pending { size: None })
            }
            Some(Entry::Failed(error)) => Err(LoadError::Loading(error.clone())),
            Some(Entry::Ready { bytes: None, .. }) | None => {
                // Refused rows leave no Pending marker. egui polls again
                // when a running job frees a permit and wakes the window.
                if let Ok(job) = self.inner.jobs.clone().try_acquire_owned() {
                    entries.insert(uri.to_string(), Entry::Pending(ArtUse::Display));
                    let epoch = self.inner.epoch.load(Ordering::Acquire);
                    drop(entries);
                    self.inner.start(
                        self.inner.repaint.callback(ctx),
                        uri.to_string(),
                        job,
                        epoch,
                    );
                }
                Ok(BytesPoll::Pending { size: None })
            }
        }
    }

    fn forget(&self, uri: &str) {
        self.inner
            .entries
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(uri);
        // Included images (e.g. playlist previews) have a single unscaled
        // texture. When their owner forgets the bytes, egui drops that handle.
        if uri.starts_with("bytes://") {
            self.inner
                .textures
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(uri);
        }
    }

    fn forget_all(&self) {
        // Same lock order as settle and discard. Admission observes one
        // consistent generation, even when racing a cache clear.
        let mut generations = self
            .inner
            .discards
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let mut entries = self.inner.entries.lock().unwrap_or_else(|p| p.into_inner());
        self.inner.epoch.fetch_add(1, Ordering::AcqRel);
        self.inner.added_bytes.store(0, Ordering::Relaxed);
        self.inner.media().clear();
        *generations = HashMap::new();
        *entries = HashMap::new();
        *self
            .inner
            .textures
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = HashMap::new();
    }

    fn byte_size(&self) -> usize {
        self.inner
            .entries
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .values()
            .map(|entry| match entry {
                Entry::Ready {
                    bytes: Some(bytes), ..
                } => bytes.len(),
                _ => 0,
            })
            .sum()
    }
}

/// The most colours [`art_palette`] reads from one cover.
const PALETTE_COLOURS: usize = 4;
/// The share of a cover a colour must hold, by the weight that favours vivid
/// mid-tones, to join its palette, so a few stray pixels colour nothing.
const PALETTE_SHARE: f32 = 0.06;
/// How far round the colour wheel two palette colours must be apart, as a
/// fraction of a turn.
const PALETTE_HUE_GAP: f32 = 1.0 / 12.0;

/// The colours that represent an album cover, at most four,
/// for the player bar's visualizer to sweep across. The first is the cover's
/// accent, suitable for tinting a dark or light surface: the most common
/// saturated hue, with its lightness pulled into a range that still reads as
/// a background. The rest are the cover's other hues, the most common first,
/// each far enough round the colour wheel from the ones before to tell apart;
/// its greys count as one colour. Empty for a cover with no colour to
/// give; an error when the bytes do not decode, so the cover can be
/// downloaded again.
pub fn art_palette(bytes: &[u8]) -> Result<Vec<[u8; 3]>, String> {
    let decoded =
        decode(bytes).map_err(|error| format!("the cover's bytes do not decode: {error}"))?;
    let Some(buckets) = art_buckets(&decoded) else {
        return Ok(Vec::new());
    };
    let total = buckets.iter().map(|(weight, _)| weight).sum::<u64>() as f32;
    // Each bucket joins the first group whose colour it cannot be told from,
    // so a hue spread over many nearby buckets is weighed as one.
    let mut groups: Vec<(u64, [u8; 3])> = Vec::new();
    for (weight, colour) in buckets {
        match groups
            .iter_mut()
            .find(|(_, group)| !distinct_colours(*group, colour))
        {
            Some(group) => group.0 += weight,
            None => groups.push((weight, colour)),
        }
    }
    // The accent leads whatever its group weighs: it is the colour the
    // interface is tinted with, and the visualizer's bass when it is a hue.
    groups[1..].sort_by_key(|(weight, _)| std::cmp::Reverse(*weight));
    let accent = groups[0].1;
    Ok(std::iter::once(accent)
        .chain(
            groups[1..]
                .iter()
                .filter(|(weight, _)| *weight as f32 >= total * PALETTE_SHARE)
                .map(|(_, colour)| *colour),
        )
        .take(PALETTE_COLOURS)
        .collect())
}

/// Whether `rgb` shows a hue rather than a grey: saturated enough, and light
/// enough that its hue shows.
pub fn has_hue([r, g, b]: [u8; 3]) -> bool {
    let (max, min) = (r.max(g).max(b) as f32, r.min(g).min(b) as f32);
    max >= 48.0 && (max - min) / max >= 0.2
}

/// Whether a palette can tell two colours apart: two hues far enough round
/// the colour wheel, or a hue and a grey. Two greys are one colour, as the
/// visualizer would draw them.
fn distinct_colours(a: [u8; 3], b: [u8; 3]) -> bool {
    match (has_hue(a), has_hue(b)) {
        (true, true) => {
            let turn = (hue(a) - hue(b)).abs();
            turn.min(1.0 - turn) >= PALETTE_HUE_GAP
        }
        (false, false) => false,
        _ => true,
    }
}

/// `rgb`'s place on the colour wheel, as a fraction of a turn from red.
fn hue(rgb: [u8; 3]) -> f32 {
    egui::ecolor::Hsva::from_srgb(rgb).h
}

/// A cover's colours, heaviest first: its pixels in buckets of nearby
/// colours, each weighed toward vivid mid-tones so black borders and white
/// text lose, with the bucket's average colour.
fn art_buckets(decoded: &image::DynamicImage) -> Option<Vec<(u64, [u8; 3])>> {
    let small = decoded.thumbnail(48, 48).to_rgb8();
    let mut buckets: HashMap<(u8, u8, u8), (u64, [u64; 3])> = HashMap::new();
    for pixel in small.pixels() {
        let [r, g, b] = pixel.0;
        let (max, min) = (r.max(g).max(b) as f32, r.min(g).min(b) as f32);
        let saturation = if max == 0.0 { 0.0 } else { (max - min) / max };
        let lightness = (max + min) / 510.0;
        // Weight toward vivid mid-tones so black borders and white text lose.
        let weight = (1.0 + saturation * 6.0) * (1.0 - (lightness - 0.5).abs() * 1.4).max(0.05);
        let weight = (weight * 100.0) as u64;
        let key = (r >> 4, g >> 4, b >> 4);
        let bucket = buckets.entry(key).or_insert((0, [0, 0, 0]));
        bucket.0 += weight;
        bucket.1[0] += r as u64 * weight;
        bucket.1[1] += g as u64 * weight;
        bucket.1[2] += b as u64 * weight;
    }
    let mut buckets: Vec<_> = buckets
        .into_iter()
        .filter(|(_, (weight, _))| *weight > 0)
        .collect();
    // The key settles ties, so a cover always gives the same colours.
    buckets.sort_by(|(a_key, (a, _)), (b_key, (b, _))| b.cmp(a).then(a_key.cmp(b_key)));
    let buckets: Vec<_> = buckets
        .into_iter()
        .map(|(_, (weight, sum))| (weight, sum.map(|channel| (channel / weight) as u8)))
        .collect();
    (!buckets.is_empty()).then_some(buckets)
}

/// Blur applied to the full-window lyrics backdrop.
const LYRICS_BLUR: f32 = 9.0;

/// Blur applied to a library thumbnail standing in for a cover.
///
/// Softening happens at the same bounded size as the backdrop, so this is
/// weaker than the backdrop's radius: the thumbnail already carries little
/// detail, and a heavier blur smears it into flat colour.
const COVER_BLUR: f32 = 1.5;

/// Softened covers held at once, for library artwork seen recently.
// Each preview can consume 256 KiB. Bound the texture set to 3 MiB
// and the number of decoded results waiting for a frame to four.
const HELD_COVERS: usize = 12;
const PENDING_PREVIEWS: usize = 4;
const MAX_PREVIEW_FAILURES: usize = 256;

#[derive(Default)]
pub struct LyricsBackdrop {
    uri: Option<String>,
    requested: bool,
    retry_at: Option<Instant>,
    pending: Option<std::sync::mpsc::Receiver<Result<Option<egui::ColorImage>, String>>>,
    texture: Option<egui::TextureHandle>,
    /// Whether `texture` has no see-through pixel.
    opaque: bool,
}

/// How long a backdrop whose artwork failed to download waits to ask again.
const BACKDROP_RETRY: Duration = Duration::from_secs(3);

impl LyricsBackdrop {
    /// The blurred backdrop for `uri`.
    ///
    /// The artwork is fetched here, from the disk cache or the network,
    /// rather than read from the bytes the image loader holds: a cover
    /// painted on the same screen releases those bytes as soon as its
    /// texture exists, and a backdrop waiting on them could wait forever.
    /// Until the new song's backdrop is ready the previous one stays, so a
    /// change of song never flashes black.
    pub fn texture(
        &mut self,
        ctx: &egui::Context,
        loader: &ArtLoader,
        uri: Option<&str>,
    ) -> Option<&egui::TextureHandle> {
        if self.uri.as_deref() != uri {
            *self = Self {
                uri: uri.map(str::to_owned),
                texture: self.texture.take().filter(|_| uri.is_some()),
                opaque: self.opaque,
                ..Default::default()
            };
        }
        let uri = uri?;
        let due = self.retry_at.is_none_or(|at| Instant::now() >= at);
        if !self.requested && due && is_art(uri) {
            self.requested = true;
            self.retry_at = None;
            let (tx, rx) = std::sync::mpsc::channel();
            self.pending = Some(rx);
            let repaint = loader.inner.repaint.callback(ctx);
            let inner = Arc::clone(&loader.inner);
            let url = uri.to_string();
            loader.inner.runtime.spawn(async move {
                let result = match inner.fetch(&url).await {
                    Ok(bytes) => inner
                        .runtime
                        .spawn_blocking(move || blurred_background(&bytes, LYRICS_BLUR))
                        .await
                        .map_err(|error| error.to_string()),
                    Err(error) => Err(error),
                };
                let _ = tx.send(result);
                repaint();
            });
        }
        if let Some(receiver) = &self.pending {
            match receiver.try_recv() {
                Ok(Ok(image)) => {
                    self.opaque = image
                        .as_ref()
                        .is_some_and(|image| image.pixels().iter().all(|pixel| pixel.a() == 255));
                    self.texture = image.map(|image| {
                        ctx.load_texture("lyrics-backdrop", image, egui::TextureOptions::LINEAR)
                    });
                    self.pending = None;
                }
                Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.requested = false;
                    self.retry_at = Some(Instant::now() + BACKDROP_RETRY);
                    ctx.request_repaint_after(BACKDROP_RETRY);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        self.texture.as_ref()
    }

    /// Whether the backdrop last handed out fills its whole picture. A
    /// cover with see-through parts, as a local file can carry, shows
    /// whatever is painted behind it through them.
    pub fn is_opaque(&self) -> bool {
        self.opaque
    }
}

/// Softened artwork for covers that are still loading, one entry per URL.
///
/// A library row's small thumbnail is already on screen when its page opens,
/// so enlarging it blurred stands in for the cover until the full artwork
/// arrives. Blurring happens off the UI thread and the result is kept, so a
/// cover that is opened, left, and opened again shows softened art at once.
struct SoftenedCover {
    texture: egui::TextureHandle,
    last_used: Instant,
}

/// A softened cover, `None` when the artwork could not be decoded, or why it
/// could not be read for now.
type SoftenedResult = (String, Result<Option<egui::ColorImage>, String>);

pub struct SoftenedCovers {
    textures: HashMap<String, SoftenedCover>,
    pending: HashSet<String>,
    failed: HashSet<String>,
    /// Artwork that could not be read, and when to ask for it again.
    retry_at: HashMap<String, Instant>,
    ready_tx: std::sync::mpsc::Sender<SoftenedResult>,
    ready_rx: std::sync::mpsc::Receiver<SoftenedResult>,
}

impl Default for SoftenedCovers {
    fn default() -> Self {
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        Self {
            textures: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            retry_at: HashMap::new(),
            ready_tx,
            ready_rx,
        }
    }
}

impl SoftenedCovers {
    fn mark_failed(&mut self, uri: String) {
        if self.failed.len() >= MAX_PREVIEW_FAILURES {
            self.failed.clear();
        }
        self.failed.insert(uri);
    }
    fn receive_ready(&mut self, ctx: &egui::Context) {
        while let Ok((ready_uri, result)) = self.ready_rx.try_recv() {
            self.pending.remove(&ready_uri);
            let image = match result {
                Ok(image) => image,
                Err(_) => {
                    if self.retry_at.len() >= MAX_PREVIEW_FAILURES {
                        self.retry_at.retain(|_, when| *when > Instant::now());
                        if self.retry_at.len() >= MAX_PREVIEW_FAILURES {
                            self.retry_at.clear();
                        }
                    }
                    self.retry_at
                        .insert(ready_uri, Instant::now() + BACKDROP_RETRY);
                    ctx.request_repaint_after(BACKDROP_RETRY);
                    continue;
                }
            };
            if let Some(image) = image {
                if self.textures.len() >= HELD_COVERS
                    && let Some(oldest) = self
                        .textures
                        .iter()
                        .min_by_key(|(_, cover)| cover.last_used)
                        .map(|(uri, _)| uri.clone())
                {
                    self.textures.remove(&oldest);
                }
                let texture =
                    ctx.load_texture("softened-cover", image, egui::TextureOptions::LINEAR);
                self.textures.insert(
                    ready_uri,
                    SoftenedCover {
                        texture,
                        last_used: Instant::now(),
                    },
                );
            } else {
                self.mark_failed(ready_uri);
            }
        }
    }

    /// The softened cover for `uri`, blurring it in the background the first
    /// time it is asked for.
    pub fn texture(
        &mut self,
        ctx: &egui::Context,
        loader: &ArtLoader,
        uri: &str,
    ) -> Option<egui::TextureHandle> {
        self.receive_ready(ctx);
        if let Some(cover) = self.textures.get_mut(uri) {
            cover.last_used = Instant::now();
            return Some(cover.texture.clone());
        }
        if self.failed.contains(uri)
            || self.pending.contains(uri)
            || self.pending.len() >= PENDING_PREVIEWS
            || self
                .retry_at
                .get(uri)
                .is_some_and(|at| Instant::now() < *at)
        {
            return None;
        }
        if !is_art(uri) {
            self.mark_failed(uri.to_string());
            return None;
        }
        // Read from the disk cache, or the network, rather than from egui's
        // decoded image: painted covers let that go once their texture
        // exists, and their encoded bytes along with it.
        self.retry_at.remove(uri);
        self.pending.insert(uri.to_string());
        let ready_tx = self.ready_tx.clone();
        let ready_uri = uri.to_string();
        let repaint = loader.inner.repaint.callback(ctx);
        let inner = Arc::clone(&loader.inner);
        loader.inner.runtime.spawn(async move {
            let result = match inner.fetch(&ready_uri).await {
                Ok(bytes) => inner
                    .runtime
                    .spawn_blocking(move || blurred_background(&bytes, COVER_BLUR))
                    .await
                    .map_err(|error| error.to_string()),
                Err(error) => Err(error),
            };
            let _ = ready_tx.send((ready_uri, result));
            repaint();
        });
        None
    }
}

fn blurred_background(bytes: &[u8], sigma: f32) -> Option<egui::ColorImage> {
    Some(blurred_image(decode(bytes).ok()?, sigma))
}

fn blurred_image(image: image::DynamicImage, sigma: f32) -> egui::ColorImage {
    let thumb = image.thumbnail(256, 256);
    drop(image);
    into_cover_image(thumb.blur(sigma))
}

/// JPEG covers already have the layout egui's RGB constructor expects.
/// Avoid a second full-size copy just to insert an opaque alpha channel.
fn into_cover_image(image: image::DynamicImage) -> egui::ColorImage {
    let size = [image.width() as usize, image.height() as usize];
    match image {
        image::DynamicImage::ImageRgb8(rgb) => egui::ColorImage::from_rgb(size, rgb.as_raw()),
        other => egui::ColorImage::from_rgba_unmultiplied(size, other.into_rgba8().as_raw()),
    }
}

/// Decodes artwork, within the same bounds as every other decode here.
fn decode(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    if bytes.len() > MAX_ART_BYTES {
        return Err("artwork is too large".to_string());
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|error| error.to_string())
}

/// `image` scaled so its longer side is `pixels`, with a Lanczos filter:
/// every source pixel counts towards the result, so fine detail such as a
/// logo stays sharp instead of breaking up. Artwork already that small or
/// smaller is left as it is rather than enlarged.
///
/// A large reduction first averages the artwork down to twice the size
/// wanted, which is cheap: Lanczos then weighs a few source pixels for each
/// pixel rather than dozens, for the same picture.
fn scaled(image: image::DynamicImage, pixels: u32) -> egui::ColorImage {
    let longer = image.width().max(image.height());
    let image = if longer > pixels {
        let scale = pixels as f32 / longer as f32;
        let width = ((image.width() as f32 * scale).round() as u32).max(1);
        let height = ((image.height() as f32 * scale).round() as u32).max(1);
        let image = if longer > pixels * 2 {
            let thumb = image.thumbnail(width * 2, height * 2);
            drop(image);
            thumb
        } else {
            image
        };
        // Through DynamicImage, whose resize is compiled in the image crate
        // and so optimised even in a development build of this one.
        let resized = image.resize_exact(width, height, image::imageops::FilterType::Lanczos3);
        drop(image);
        resized
    } else {
        image
    };
    into_cover_image(image)
}

/// How many covers are scaled at once. Each takes a core while it lasts. A
/// fast scroll asks for dozens in a moment, and scaling them all at once
/// left the interface and the rest of the machine short of cores.
const SCALING_AT_ONCE: usize = 2;

/// How long a copy waits its turn after it was last asked for. A cover
/// scrolled past before its turn came is not made at all, and one made after
/// it was scrolled past is let go of rather than held.
const SCALING_STALE: Duration = Duration::from_millis(500);

/// A copy of a cover in the scaler: waiting its turn, with the artwork's
/// bytes and when a frame last asked for it, being made, or made, with when
/// it was made or last asked for. egui asks for a made copy once, to make
/// its texture, and the painter then lets it go; one nobody asks for is a
/// cover that left the screen while it was made.
enum Slot {
    Waiting {
        asked: Instant,
        bytes: Bytes,
        pixels: u32,
    },
    Working(u64),
    Ready {
        result: Result<Arc<egui::ColorImage>, String>,
        asked: Instant,
    },
}

#[derive(Default)]
struct Scaling {
    next_job: u64,
    slots: HashMap<String, Slot>,
    /// Threads making copies now, at most [`SCALING_AT_ONCE`].
    workers: usize,
}

impl Scaling {
    // A clear followed by a new request can reuse the very same URI.
    // The old decoder must not complete the new slot.
    fn complete(
        &mut self,
        uri: &str,
        job: u64,
        result: Result<Arc<egui::ColorImage>, String>,
    ) -> bool {
        let Some(slot) = self.slots.get_mut(uri) else {
            return false;
        };
        if !matches!(slot,Slot::Working(id) if *id==job) {
            return false;
        }
        *slot = Slot::Ready {
            result,
            asked: Instant::now(),
        };
        true
    }
}

/// Makes the copy of a cover that egui uploads: the artwork from
/// [`ArtLoader`], decoded and scaled to the pixels it is drawn at, off the
/// UI thread. The GPU then holds a texture of that size, not of the source,
/// and a 300 pixel source drawn at 60 pixels keeps the detail a 64 pixel
/// rendition from Spotify loses to its compression.
///
/// A few copies are made at a time, those asked for most recently first.
pub struct CoverScaler {
    repaint: Repaint,
    runtime: tokio::runtime::Handle,
    state: Arc<Mutex<Scaling>>,
}

impl CoverScaler {
    pub fn new(runtime: tokio::runtime::Handle) -> Self {
        Self {
            runtime,
            repaint: Repaint::default(),
            state: Arc::default(),
        }
    }
}

/// Makes the waiting copies, the most recently asked for first, until none
/// is left, and drops those nobody has asked for lately.
fn scale_waiting(queue: Weak<Mutex<Scaling>>, repaint: impl Fn()) {
    // Drop queued work with its window. Hold a strong reference only
    // while working on a single image.
    while let Some(state) = queue.upgrade() {
        let (uri, bytes, pixels, job) = {
            let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
            let now = Instant::now();
            let before = state.slots.len();
            state.slots.retain(|_, slot| match slot {
                Slot::Waiting { asked, .. } => now.duration_since(*asked) < SCALING_STALE,
                _ => true,
            });
            let dropped = state.slots.len() < before;
            let next = state
                .slots
                .iter()
                .filter_map(|(uri, slot)| match slot {
                    Slot::Waiting { asked, .. } => Some((*asked, uri)),
                    _ => None,
                })
                .max_by_key(|(asked, _)| *asked)
                .map(|(_, uri)| uri.clone());
            let Some(uri) = next else {
                state.workers -= 1;
                drop(state);
                // Never re-enter egui while holding the scaler lock.
                if dropped {
                    repaint();
                }
                return;
            };
            let job = state.next_job;
            state.next_job = job.wrapping_add(1);
            match state.slots.insert(uri.clone(), Slot::Working(job)) {
                Some(Slot::Waiting { bytes, pixels, .. }) => (uri, bytes, pixels, job),
                _ => unreachable!("the copy chosen was waiting"),
            }
        };
        // A copy that cannot be made is an error, never a copy that stays
        // pending for good.
        let result = std::panic::catch_unwind(|| {
            decode(&bytes).map(|image| Arc::new(scaled(image, pixels)))
        })
        .unwrap_or_else(|_| Err("the cover could not be scaled".to_string()));
        let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
        if state.complete(&uri, job, result) {
            drop(state);
            repaint();
        }
    }
}

impl ImageLoader for CoverScaler {
    fn id(&self) -> &str {
        "spotifast::CoverScaler"
    }

    fn load(&self, ctx: &egui::Context, uri: &str, _: SizeHint) -> ImageLoadResult {
        let Some((url, pixels)) = parse_scaled(uri) else {
            return Err(LoadError::NotSupported);
        };
        match self
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .slots
            .get_mut(uri)
        {
            Some(Slot::Ready { result, asked }) => {
                *asked = Instant::now();
                return match result {
                    Ok(image) => Ok(ImagePoll::Ready {
                        image: Arc::clone(image),
                    }),
                    Err(error) => Err(LoadError::Loading(error.clone())),
                };
            }
            Some(Slot::Waiting { asked, .. }) => {
                *asked = Instant::now();
                return Ok(ImagePoll::Pending { size: None });
            }
            Some(Slot::Working(_)) => return Ok(ImagePoll::Pending { size: None }),
            None => {}
        }
        let bytes = match ctx.try_load_bytes(url)? {
            BytesPoll::Pending { .. } => return Ok(ImagePoll::Pending { size: None }),
            BytesPoll::Ready { bytes, .. } => bytes,
        };
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        state.slots.insert(
            uri.to_string(),
            Slot::Waiting {
                asked: Instant::now(),
                bytes,
                pixels,
            },
        );
        if state.workers < SCALING_AT_ONCE {
            state.workers += 1;
            drop(state);
            let state = Arc::downgrade(&self.state);
            let repaint = self.repaint.callback(ctx);
            self.runtime
                .spawn_blocking(move || scale_waiting(state, repaint));
        }
        Ok(ImagePoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .slots
            .remove(uri);
    }

    fn forget_all(&self) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .slots
            .clear();
    }

    fn byte_size(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .slots
            .values()
            .map(|slot| match slot {
                Slot::Ready {
                    result: Ok(image), ..
                } => image.pixels().len() * 4,
                _ => 0,
            })
            .sum()
    }

    fn has_pending(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .slots
            .values()
            .any(|slot| !matches!(slot, Slot::Ready { .. }))
    }

    fn end_pass(&self, _: u64) {
        let now = Instant::now();
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .slots
            .retain(|_, slot| match slot {
                Slot::Ready { asked, .. } => now.duration_since(*asked) < SCALING_STALE,
                _ => true,
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    async fn serve_artwork(status: &str, bytes: Vec<u8>) -> (String, tokio::task::JoinHandle<()>) {
        serve_artwork_sized(status, bytes, true).await
    }

    /// Without a declared length the body runs until the connection closes.
    async fn serve_artwork_sized(
        status: &str,
        bytes: Vec<u8>,
        declare_length: bool,
    ) -> (String, tokio::task::JoinHandle<()>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/cover", listener.local_addr().unwrap());
        let length = if declare_length {
            format!("Content-Length: {}\r\n", bytes.len())
        } else {
            String::new()
        };
        let header = format!("HTTP/1.1 {status}\r\n{length}Connection: close\r\n\r\n");
        let server = tokio::spawn(async move {
            tokio::time::timeout(Duration::from_secs(10), async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(socket.read_u8().await.unwrap());
                    assert!(request.len() < 8192);
                }
                socket.write_all(header.as_bytes()).await.unwrap();
                // A client that refuses the body hangs up partway through.
                let _ = socket.write_all(&bytes).await;
            })
            .await
            .expect("the owned artwork request completes");
        });
        (url, server)
    }

    fn artwork_test_runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    fn artwork_test_loader(runtime: &tokio::runtime::Runtime, dir: PathBuf) -> ArtLoader {
        ArtLoader::new(
            crate::http::plain_builder()
                .no_proxy()
                .timeout(Duration::from_secs(10))
                .build()
                .unwrap(),
            runtime.handle().clone(),
            dir,
        )
    }

    #[cfg(any(windows, unix))]
    #[test]
    fn linked_cache_artwork_does_not_replace_or_discard_external_files() {
        let root =
            std::env::temp_dir().join(format!("spotirust-linked-art-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let dir = root.join("art");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let loader = artwork_test_loader(&runtime, dir.clone());
        let url = "https://example.invalid/art";
        let target = root.join("keep");
        std::fs::create_dir(&target).unwrap();
        let keep = target.join(loader.inner.cache_path(url).file_name().unwrap());
        std::fs::write(&keep, b"keep").unwrap();
        std::fs::remove_dir(&dir).unwrap();
        if crate::storage::link_test_directory(&target, &dir) {
            assert!(loader.inner.stage_cache(url, b"new").is_none());
            loader.discard(url);
            assert_eq!(std::fs::read(&keep).unwrap(), b"keep");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The temporary files cache writes left in `dir`.
    fn temporaries(dir: &std::path::Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| {
                        path.extension()
                            .is_some_and(|extension| extension == "part")
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    async fn wait_for_artwork_file(path: &std::path::Path, expected: &[u8]) {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if tokio::fs::read(path)
                    .await
                    .is_ok_and(|bytes| bytes == expected)
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the background writer completes while its runtime is alive");
    }

    #[test]
    fn downloaded_artwork_survives_caller_drop_and_reloads_without_network() {
        let dir =
            std::env::temp_dir().join(format!("spotifast-art-roundtrip-{}", std::process::id()));
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, dir.clone());
        let expected: Vec<u8> = (0..256 * 1024).map(|index| (index % 251) as u8).collect();
        let url = runtime.block_on(async {
            let (url, server) = serve_artwork("200 OK", expected.clone()).await;
            let bytes = loader.fetch(&url).await.expect("downloaded artwork");
            assert_eq!(&*bytes, expected.as_slice());
            drop(bytes);
            server.await.unwrap();
            wait_for_artwork_file(&loader.inner.cache_path(&url), &expected).await;
            url
        });
        let path = loader.inner.cache_path(&url);
        drop(loader);
        runtime.shutdown_timeout(Duration::from_secs(10));
        assert_eq!(std::fs::read(&path).unwrap(), expected);
        assert!(temporaries(&dir).is_empty());

        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, dir.clone());
        // The server is gone. A new loader must recover the original bytes
        // from the completed cache, without requesting the URL again.
        assert_eq!(&*runtime.block_on(loader.fetch(&url)).unwrap(), expected);
        assert_eq!(loader.cached_file(&url), Some(path));
        drop(loader);
        runtime.shutdown_timeout(Duration::from_secs(10));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn artwork_cache_write_failure_keeps_download_usable() {
        let dir = std::env::temp_dir().join(format!(
            "spotifast-art-write-failure-{}",
            std::process::id()
        ));
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, dir.clone());
        let (bytes, path, url) = runtime.block_on(async {
            let (url, server) = serve_artwork("200 OK", b"complete artwork".to_vec()).await;
            let path = loader.inner.cache_path(&url);
            // A directory cannot be replaced by a file, even by an admin.
            std::fs::create_dir(&path).unwrap();
            let bytes = loader
                .fetch(&url)
                .await
                .expect("display does not depend on caching");
            server.await.unwrap();
            (bytes, path, url)
        });
        // The same write again, here, so its end is known.
        loader
            .inner
            .write_cache(&url, b"complete artwork", loader.inner.discarded(&url));
        drop(loader);
        runtime.shutdown_timeout(Duration::from_secs(10));
        assert_eq!(&*bytes, b"complete artwork");
        assert!(
            path.is_dir(),
            "the failed replacement preserves the old path"
        );
        assert!(temporaries(&dir).is_empty(), "nor leaves its temporary");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejected_artwork_responses_do_not_create_cache_files() {
        let dir =
            std::env::temp_dir().join(format!("spotifast-art-rejected-{}", std::process::id()));
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, dir.clone());
        runtime.block_on(async {
            for (status, body, declare_length, message) in [
                (
                    "404 Not Found",
                    Vec::new(),
                    true,
                    "artwork request failed: 404",
                ),
                (
                    "200 OK",
                    vec![1; MAX_ART_BYTES + 1],
                    true,
                    "artwork is too large",
                ),
                (
                    "200 OK",
                    vec![1; MAX_ART_BYTES + 1],
                    false,
                    "artwork is too large",
                ),
            ] {
                let (url, server) = serve_artwork_sized(status, body, declare_length).await;
                let error = loader.fetch(&url).await.unwrap_err();
                assert!(error.starts_with(message), "{error}");
                server.await.unwrap();
            }
        });
        drop(loader);
        runtime.shutdown_timeout(Duration::from_secs(10));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn cached_png(loader: &ArtLoader, uri: &str, rgb: [u8; 3]) {
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(64, 64, image::Rgb(rgb))
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        std::fs::write(loader.inner.cache_path(uri), encoded.into_inner()).unwrap();
    }

    /// Calls `texture` until `ready` accepts its answer, as frames would.
    fn backdrop_frames(
        runtime: &tokio::runtime::Runtime,
        backdrop: &mut LyricsBackdrop,
        ctx: &egui::Context,
        loader: &ArtLoader,
        uri: Option<&str>,
        mut each_frame: impl FnMut(),
        ready: impl Fn(Option<&egui::TextureHandle>) -> bool,
    ) {
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    each_frame();
                    if ready(backdrop.texture(ctx, loader, uri)) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await
            .expect("the backdrop settles");
        });
    }

    /// #561: a cover painted beside the backdrop releases the loader's bytes
    /// every frame once its texture exists. The backdrop must still appear.
    #[test]
    fn lyrics_backdrop_appears_while_a_cover_releases_the_same_artwork() {
        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotifast-backdrop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        let uri = "https://i.scdn.co/image/backdrop";
        cached_png(&loader, uri, [200, 40, 40]);
        loader.inner.entries.lock().unwrap().insert(
            uri.into(),
            Entry::Ready {
                retained: 0,
                bytes: None,
                last_used: Instant::now(),
            },
        );
        let mut backdrop = LyricsBackdrop::default();
        backdrop_frames(
            &runtime,
            &mut backdrop,
            &ctx,
            &loader,
            Some(uri),
            || {
                loader.release_bytes(uri);
            },
            |texture| texture.is_some(),
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A new song keeps the old backdrop until its own is ready, a failed
    /// download is asked for again, and no song clears the backdrop.
    #[test]
    fn lyrics_backdrop_holds_the_previous_song_and_retries_failures() {
        let runtime = artwork_test_runtime();
        let dir =
            std::env::temp_dir().join(format!("spotifast-backdrop-retry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        let first = "https://i.scdn.co/image/first";
        // Nothing listens here, so the first attempt at this song fails.
        let second = "http://127.0.0.1:9/second";
        cached_png(&loader, first, [200, 40, 40]);
        let mut backdrop = LyricsBackdrop::default();
        backdrop_frames(
            &runtime,
            &mut backdrop,
            &ctx,
            &loader,
            Some(first),
            || {},
            |t| t.is_some(),
        );
        let shown = backdrop.texture.as_ref().unwrap().id();

        backdrop_frames(
            &runtime,
            &mut backdrop,
            &ctx,
            &loader,
            Some(second),
            || {},
            |t| {
                assert_eq!(t.map(|t| t.id()), Some(shown), "the old backdrop stays");
                true
            },
        );
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                while backdrop.retry_at.is_none() {
                    backdrop.texture(&ctx, &loader, Some(second));
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await
            .expect("the failed download is noticed");
        });
        assert_eq!(backdrop.texture.as_ref().map(|t| t.id()), Some(shown));

        cached_png(&loader, second, [40, 40, 200]);
        backdrop.retry_at = Some(Instant::now());
        backdrop_frames(
            &runtime,
            &mut backdrop,
            &ctx,
            &loader,
            Some(second),
            || {},
            |t| t.is_some_and(|t| t.id() != shown),
        );

        assert!(backdrop.texture(&ctx, &loader, None).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A cover with see-through parts shows the window through them, so the
    /// backdrop says whether its picture is whole. The answer goes with the
    /// picture on screen: while the next song's artwork fails to arrive, it
    /// is still the one for the previous song's.
    #[test]
    fn lyrics_backdrop_tells_a_see_through_cover_from_a_whole_one() {
        let runtime = artwork_test_runtime();
        let dir =
            std::env::temp_dir().join(format!("spotifast-backdrop-holes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        let holed = "https://i.scdn.co/image/holed";
        let whole = "https://i.scdn.co/image/whole";
        // Nothing listens here, so this song's artwork never arrives.
        let missing = "http://127.0.0.1:9/missing";
        let image = image::RgbaImage::from_fn(64, 64, |x, _| {
            if x < 32 {
                image::Rgba([40, 40, 200, 255])
            } else {
                image::Rgba([40, 40, 200, 0])
            }
        });
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        std::fs::write(loader.inner.cache_path(holed), bytes.into_inner()).unwrap();
        cached_png(&loader, whole, [200, 40, 40]);
        let mut backdrop = LyricsBackdrop::default();
        backdrop_frames(
            &runtime,
            &mut backdrop,
            &ctx,
            &loader,
            Some(holed),
            || {},
            |t| t.is_some(),
        );
        assert!(!backdrop.is_opaque(), "half of it is see-through");
        let shown = backdrop.texture.as_ref().unwrap().id();

        backdrop_frames(
            &runtime,
            &mut backdrop,
            &ctx,
            &loader,
            Some(whole),
            || {},
            |t| t.is_some_and(|t| t.id() != shown),
        );
        assert!(backdrop.is_opaque(), "an RGB cover is whole");
        let shown = backdrop.texture.as_ref().unwrap().id();

        let held = backdrop
            .texture(&ctx, &loader, Some(missing))
            .map(|t| t.id());
        assert_eq!(held, Some(shown), "the old backdrop stays");
        assert!(backdrop.is_opaque(), "and it is still whole");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn blurred_background_rejects_oversized_decode_before_thumbnailing() {
        let image = image::RgbImage::from_pixel(8193, 1, image::Rgb([20, 30, 40]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        assert!(blurred_background(bytes.get_ref(), LYRICS_BLUR).is_none());
    }

    fn softened_test_image() -> egui::ColorImage {
        egui::ColorImage::filled([1, 1], egui::Color32::WHITE)
    }

    /// A painted cover keeps only its texture: the encoded bytes and the
    /// decoded image both go, and a softened cover of the same artwork is
    /// still made, from the disk cache.
    #[test]
    fn painted_covers_keep_only_their_texture() {
        let runtime = artwork_test_runtime();
        let dir =
            std::env::temp_dir().join(format!("spotifast-painted-texture-{}", std::process::id()));
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        let uri = "https://i.scdn.co/image/painted";
        cached_png(&loader, uri, [20, 30, 40]);
        let bytes: Arc<[u8]> = std::fs::read(loader.inner.cache_path(uri)).unwrap().into();
        loader.inner.entries.lock().unwrap().insert(
            uri.into(),
            Entry::Ready {
                retained: bytes.len(),
                bytes: Some(bytes),
                last_used: Instant::now(),
            },
        );
        let decoded_bytes = |ctx: &egui::Context| -> usize {
            ctx.loaders()
                .image
                .lock()
                .iter()
                .map(|loader| loader.byte_size())
                .sum()
        };
        let texture_ready = |ctx: &egui::Context| {
            matches!(
                ctx.try_load_texture(uri, COVER_TEXTURE, Default::default()),
                Ok(egui::load::TexturePoll::Ready { .. })
            )
        };
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                while !texture_ready(&ctx) {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                assert!(decoded_bytes(&ctx) > 0, "egui decoded the cover");
                // What painting the cover does on the frame its texture appears.
                assert!(loader.release_bytes(uri));
                forget_decoded(&ctx, uri);
                assert!(!loader.release_bytes(uri), "only the first frame releases");
                assert_eq!(decoded_bytes(&ctx), 0, "the decoded copy is let go");
                assert!(texture_ready(&ctx), "the texture stays");

                let mut covers = SoftenedCovers::default();
                loop {
                    let texture = covers.texture(&ctx, &loader, uri);
                    assert!(
                        matches!(
                            loader.inner.entries.lock().unwrap().get(uri),
                            Some(Entry::Ready { bytes: None, .. })
                        ),
                        "softening must not restart the byte loader"
                    );
                    if let Some(texture) = texture {
                        assert_eq!(texture.resolution(), [256, 256]);
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                assert!(covers.pending.is_empty());
            })
            .await
            .expect("a painted cover is softened from the disk cache");
        });
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Artwork that cannot be read right now, offline say, is asked for
    /// again a little later rather than given up on.
    #[test]
    fn softened_cover_retries_artwork_it_could_not_read() {
        let ctx = egui::Context::default();
        let mut covers = SoftenedCovers::default();
        covers.pending.insert("offline".to_string());
        covers
            .ready_tx
            .send(("offline".to_string(), Err("no network".to_string())))
            .unwrap();
        covers.receive_ready(&ctx);
        assert!(covers.pending.is_empty());
        assert!(!covers.failed.contains("offline"));
        assert!(covers.retry_at.contains_key("offline"));
    }

    #[test]
    fn softened_cover_pending_requests_are_deduplicated() {
        let runtime = artwork_test_runtime();
        let dir =
            std::env::temp_dir().join(format!("spotifast-softened-pending-{}", std::process::id()));
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        let mut covers = SoftenedCovers::default();
        covers.pending.insert("pending".to_string());

        assert!(covers.texture(&ctx, &loader, "pending").is_none());
        assert_eq!(covers.pending.len(), 1);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn softened_cover_completion_and_failure_clear_pending_state() {
        let ctx = egui::Context::default();
        let mut covers = SoftenedCovers::default();
        covers.pending.insert("ready".to_string());
        covers.pending.insert("broken".to_string());
        covers
            .ready_tx
            .send(("ready".to_string(), Ok(Some(softened_test_image()))))
            .unwrap();
        covers
            .ready_tx
            .send(("broken".to_string(), Ok(None)))
            .unwrap();

        covers.receive_ready(&ctx);

        assert!(covers.pending.is_empty());
        assert!(covers.textures.contains_key("ready"));
        assert!(covers.failed.contains("broken"));
    }

    #[test]
    fn softened_cover_completion_evicts_the_oldest_texture() {
        let ctx = egui::Context::default();
        let mut covers = SoftenedCovers::default();
        let now = Instant::now();
        for index in 0..HELD_COVERS {
            covers.textures.insert(
                format!("cover-{index}"),
                SoftenedCover {
                    texture: ctx.load_texture(
                        format!("cover-{index}"),
                        softened_test_image(),
                        egui::TextureOptions::LINEAR,
                    ),
                    last_used: now + Duration::from_secs(index as u64),
                },
            );
        }
        covers.pending.insert("fresh".to_string());
        covers
            .ready_tx
            .send(("fresh".to_string(), Ok(Some(softened_test_image()))))
            .unwrap();

        covers.receive_ready(&ctx);

        assert_eq!(covers.textures.len(), HELD_COVERS);
        assert!(!covers.textures.contains_key("cover-0"));
        assert!(covers.textures.contains_key("fresh"));
    }

    #[test]
    fn blurred_background_blurs_edges_and_bounds_texture_size() {
        let image = image::RgbImage::from_fn(640, 320, |x, _| {
            if x < 320 {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 255])
            }
        });
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let background = blurred_background(bytes.get_ref(), LYRICS_BLUR).expect("valid artwork");
        assert_eq!(background.resolution(), [256, 128]);
        let center = background.pixels()[64 * 256 + 128];
        assert!(
            center.r() > 40 && center.b() > 40,
            "the edge must be blurred: {center:?}"
        );
        assert!(
            background.pixels()[0].r() > 240,
            "the cover's colors remain recognizable"
        );
        assert!(blurred_background(b"broken artwork", LYRICS_BLUR).is_none());
    }

    /// The media controls ask for a file rather than a URL, and have to be
    /// told "not yet" rather than handed a path to nothing: macOS loads cover
    /// art itself and dereferences a failed load without checking it, which
    /// takes the whole process with it.
    #[test]
    fn a_cached_file_is_named_only_once_it_is_really_there() {
        let dir = std::env::temp_dir().join(format!("spotifast-art-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("a runtime to hand the loader");
        let loader = ArtLoader::new(
            crate::http::plain_client(),
            runtime.handle().clone(),
            dir.clone(),
        );
        let url = "https://i.scdn.co/image/abc";

        assert_eq!(loader.cached_file(url), None, "nothing downloaded yet");

        // A half-written download never appears under its real name -- the
        // cache renames one into place -- but an empty file is not artwork.
        let path = loader.inner.cache_path(url);
        std::fs::write(&path, b"").expect("an empty file");
        assert_eq!(loader.cached_file(url), None, "empty is not artwork");

        std::fs::write(&path, b"\xff\xd8\xff jpeg-ish").expect("a file with bytes");
        assert_eq!(loader.cached_file(url), Some(path));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn media_file_downloads_keep_bytes_only_for_drawn_or_prefetched_covers() {
        // The current-thread runtime does not poll jobs. Complete each
        // download explicitly to model the race with a visible row.
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, std::env::temp_dir());
        let ctx = egui::Context::default();
        let request = |url: &str| {
            let Lookup::Probe(key) = loader.inner.media().lookup(url) else {
                panic!("expected a new song");
            };
            assert!(loader.inner.media().finish(&key, None));
            assert_eq!(loader.media_file(&ctx, url, || true), None);
            assert!(loader.inner.entries.lock().unwrap().contains_key(url));
        };
        const SIZE: usize = 128 * 1024;
        let complete = |url: &str| {
            let bytes: Arc<[u8]> = vec![42; SIZE].into();
            let witness = Arc::downgrade(&bytes);
            loader.inner.settle(
                url.to_owned(),
                Entry::Ready {
                    retained: bytes.len(),
                    bytes: Some(bytes),
                    last_used: Instant::now(),
                },
                loader.inner.discarded(url),
            );
            witness
        };
        let mut files = Vec::new();
        for i in 0..16 {
            let url = format!("https://example.invalid/{i}");
            request(&url);
            files.push(complete(&url));
        }
        assert_eq!(loader.byte_size(), 0, "media controls only need a path");
        assert!(loader.inner.entries.lock().unwrap().is_empty());
        let last = "https://example.invalid/15";
        let writer = loader.inner.discarded(last);
        loader.inner.prune_generations();
        assert_eq!(loader.inner.media().lookup(last), Lookup::Pending);
        drop(writer);
        loader.inner.prune_generations();
        let Lookup::Probe(retry) = loader.inner.media().lookup(last) else {
            panic!("a failed write must be retried after the sweep");
        };
        assert!(loader.inner.media().finish(&retry, None));
        assert!(files.iter().all(|bytes| bytes.upgrade().is_none()));
        assert_eq!(loader.inner.added_bytes.load(Ordering::Relaxed), 0);

        let row = "https://example.invalid/row";
        request(row);
        assert!(matches!(
            loader.load(&ctx, row),
            Ok(BytesPoll::Pending { .. })
        ));
        assert!(complete(row).upgrade().is_some());
        assert!(matches!(
            loader.load(&ctx, row),
            Ok(BytesPoll::Ready { .. })
        ));
        let next = "https://example.invalid/next";
        request(next);
        assert!(!loader.prefetch(&ctx, next), "join the original download");
        assert!(complete(next).upgrade().is_some());
        assert_eq!(loader.byte_size(), SIZE * 2);
        assert_eq!(loader.inner.added_bytes.load(Ordering::Relaxed), SIZE * 2);
        loader.window_gone();
        assert_eq!(loader.byte_size(), 0);
    }

    #[test]
    fn media_file_checks_once_and_wakes_after_publication() {
        let dir = std::env::temp_dir().join(format!("spotirust-media-file-{}", std::process::id()));
        let runtime = artwork_test_runtime();
        let waker = Arc::new(fastframe_shell::Waker::default());
        let loader = ArtLoader::new_with_waker(
            crate::http::plain_client(),
            runtime.handle().clone(),
            dir.clone(),
            Some(&waker),
        );
        let url = "https://example.invalid/cover";
        let path = loader.inner.cache_path(url);
        let _ = std::fs::remove_file(&path);
        let ctx = egui::Context::default();
        let (tx, rx) = std::sync::mpsc::channel();
        ctx.set_request_repaint_callback(move |_| {
            let _ = tx.send(());
        });
        waker.attach(&ctx);
        assert_eq!(loader.media_file(&ctx, url, || false), None);
        rx.recv_timeout(Duration::from_secs(5))
            .expect("probe finished");
        for _ in 0..100 {
            assert_eq!(loader.media_file(&ctx, url, || false), None);
        }
        assert!(loader.inner.entries.lock().unwrap().is_empty());
        // A change in the network budget can admit the download. This
        // current-thread runtime never polls it, so no HTTP request runs.
        assert_eq!(loader.media_file(&ctx, url, || true), None);
        assert!(!loader.prefetch(&ctx, url));

        // A fresh context also verifies that the write wakes the current
        // window even if the original one closed during the download.
        let reopened = egui::Context::default();
        let (tx, rx) = std::sync::mpsc::channel();
        reopened.set_request_repaint_callback(move |_| {
            let _ = tx.send(());
        });
        waker.attach(&reopened);
        let token = loader.inner.discarded(url);
        loader.inner.write_cache(url, b"", token.clone());
        assert!(rx.try_recv().is_err());
        loader.inner.write_cache(url, b"cover", token);
        rx.recv_timeout(Duration::from_secs(5))
            .expect("write completed");
        assert_eq!(
            loader.media_file(&reopened, url, || panic!("cache hit")),
            Some(path)
        );
        loader.forget_all();
        assert!(matches!(loader.inner.media().lookup(url), Lookup::Probe(_)));
        waker.detach();
        drop(loader);
        drop(runtime);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A local file's cover is read from the file, and kept as a file for
    /// the media controls. A file without one is remembered, so its rows
    /// keep the placeholder instead of reading it again (#1001).
    #[test]
    fn a_local_file_cover_is_read_from_the_file() {
        use crate::local_tags::tests::{apic, mp3_with};
        let dir = std::env::temp_dir().join(format!("spotifast-local-art-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, dir.join("cache"));
        let song = dir.join("song.mp3");
        std::fs::write(&song, mp3_with(&[apic(3, b"the cover")])).unwrap();
        let url = crate::local_tags::art_url(&song);
        assert!(is_art(&url));
        let bytes = runtime.block_on(loader.fetch(&url)).unwrap();
        assert_eq!(&bytes[..], b"the cover");
        runtime.block_on(wait_for_artwork_file(
            &loader.inner.cache_path(&url),
            b"the cover",
        ));
        assert!(!loader.is_coverless(&url));

        let bare = dir.join("bare.mp3");
        std::fs::write(&bare, mp3_with(&[])).unwrap();
        let bare_url = crate::local_tags::art_url(&bare);
        assert!(runtime.block_on(loader.fetch(&bare_url)).is_err());
        assert!(loader.is_coverless(&bare_url));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Bytes that do not decode are an error, not a cover without a
    /// colour, and discarding them sends the next read to the network.
    #[test]
    fn undecodable_cached_artwork_is_downloaded_again() {
        let dir =
            std::env::temp_dir().join(format!("spotifast-art-undecodable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, dir.clone());
        let mut good = Vec::new();
        image::RgbImage::from_pixel(8, 8, image::Rgb([20, 120, 200]))
            .write_to(
                &mut std::io::Cursor::new(&mut good),
                image::ImageFormat::Png,
            )
            .unwrap();
        runtime.block_on(async {
            let (url, server) = serve_artwork("200 OK", good.clone()).await;
            let path = loader.inner.cache_path(&url);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, b"not a picture").unwrap();
            let cached = loader.fetch(&url).await.unwrap();
            assert_eq!(&*cached, b"not a picture", "read from the disk cache");
            assert!(
                loader.palette(&url).await.is_err(),
                "an error, not no colour"
            );
            assert_eq!(loader.cached_file(&url), None, "discarded from disk");

            let fresh = loader.fetch(&url).await.unwrap();
            assert_eq!(&*fresh, good.as_slice(), "downloaded again");
            // The server answers once: the colour is read from the cache
            // the download writes, so wait for it to land.
            wait_for_artwork_file(&path, &good).await;
            assert!(
                loader
                    .palette(&url)
                    .await
                    .is_ok_and(|palette| !palette.is_empty())
            );
            server.await.unwrap();
        });
        drop(loader);
        runtime.shutdown_timeout(Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Two writes of the same artwork under way at once each have their own
    /// temporary file: the one found stale removes only its own, and the
    /// current one lands with its bytes.
    #[test]
    fn a_stale_cache_write_leaves_a_current_ones_alone() {
        let dir =
            std::env::temp_dir().join(format!("spotifast-art-two-writes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, dir.clone());
        let url = "https://i.scdn.co/image/two-writes";
        let stale = loader.inner.discarded(url);
        loader.discard(url);
        let current = loader.inner.discarded(url);
        let good = loader.inner.stage_cache(url, b"a later download").unwrap();
        let bad = loader.inner.stage_cache(url, b"not a picture").unwrap();
        assert_ne!(good, bad, "a temporary file each");
        loader.inner.publish_cache(url, &bad, stale);
        assert!(good.exists(), "the stale write removes only its own");
        loader.inner.publish_cache(url, &good, current);
        assert_eq!(
            std::fs::read(loader.inner.cache_path(url)).unwrap(),
            b"a later download"
        );
        assert!(temporaries(&dir).is_empty());
        drop(loader);
        runtime.shutdown_timeout(Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A cache write that was under way when its artwork was discarded
    /// does not put the discarded bytes back on disk.
    #[test]
    fn a_write_under_way_does_not_restore_discarded_artwork() {
        let dir =
            std::env::temp_dir().join(format!("spotifast-art-discard-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, dir.clone());
        let url = "https://i.scdn.co/image/undecodable";
        let started = loader.inner.discarded(url);
        loader.discard(url);
        loader.inner.write_cache(url, b"not a picture", started);
        assert_eq!(loader.cached_file(url), None, "the discard stands");
        assert!(temporaries(&dir).is_empty());

        let now = loader.inner.discarded(url);
        loader.inner.write_cache(url, b"a later download", now);
        assert!(loader.cached_file(url).is_some(), "a later write lands");
        drop(loader);
        runtime.shutdown_timeout(Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A download asked for before its artwork was discarded is not written
    /// to the disk cache: it may bring the same bad bytes.
    #[test]
    fn a_download_asked_before_a_discard_is_not_cached() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let dir = std::env::temp_dir().join(format!(
            "spotifast-art-discard-download-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        // One blocking thread runs the cache write and the check after it in
        // the order they were spawned.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .max_blocking_threads(1)
            .build()
            .unwrap();
        let loader = artwork_test_loader(&runtime, dir.clone());
        let path = runtime.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/cover", listener.local_addr().unwrap());
            let (asked, heard) = tokio::sync::oneshot::channel();
            let (answer, go) = tokio::sync::oneshot::channel::<()>();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(socket.read_u8().await.unwrap());
                }
                asked.send(()).unwrap();
                go.await.unwrap();
                let body = b"not a picture";
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                socket.write_all(header.as_bytes()).await.unwrap();
                socket.write_all(body).await.unwrap();
            });
            let inner = Arc::clone(&loader.inner);
            let download = tokio::spawn({
                let url = url.clone();
                async move { inner.fetch(&url).await }
            });
            heard.await.unwrap();
            loader.discard(&url);
            answer.send(()).unwrap();
            let bytes = download.await.unwrap().unwrap();
            assert_eq!(&*bytes, b"not a picture");
            server.await.unwrap();
            loader.inner.cache_path(&url)
        });
        // Shutting down waits for the blocking cache write the download
        // left behind, so what it did is on disk before it is looked at.
        drop(loader);
        runtime.shutdown_timeout(Duration::from_secs(10));
        assert!(!path.exists(), "the discard stands");
        assert!(temporaries(&dir).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A load that was under way when its artwork was discarded does not
    /// put the discarded bytes back in memory.
    #[test]
    fn a_load_under_way_does_not_restore_discarded_artwork() {
        let dir =
            std::env::temp_dir().join(format!("spotifast-art-discard-load-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, dir.clone());
        let url = "https://i.scdn.co/image/undecodable";
        let ready = |bytes: &[u8]| Entry::Ready {
            retained: bytes.len(),
            bytes: Some(Arc::from(bytes)),
            last_used: Instant::now(),
        };
        let started = loader.inner.discarded(url);
        loader.discard(url);
        loader
            .inner
            .settle(url.to_string(), ready(b"not a picture"), started);
        assert!(!loader.is_ready(url), "the discard stands");

        let now = loader.inner.discarded(url);
        loader
            .inner
            .settle(url.to_string(), ready(b"a later download"), now);
        assert!(loader.is_ready(url), "a later load lands");
        drop(loader);
        runtime.shutdown_timeout(Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn burst_trim_evicts_old_textures_without_retrying_failed_downloads() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let loader = ArtLoader::new(
            crate::http::plain_client(),
            runtime.handle().clone(),
            std::env::temp_dir(),
        );
        let ctx = egui::Context::default();
        for i in 0..8 {
            let url = format!("https://example.invalid/{i}");
            let entry = Entry::Ready {
                bytes: None,
                retained: 0,
                last_used: Instant::now() - Duration::from_secs(8 - i),
            };
            loader
                .inner
                .settle(url.clone(), entry, loader.inner.discarded(&url));
            loader.note_texture(&url, &url, 1024, 1024);
        }
        let failed = "https://example.invalid/not-found";
        loader.inner.settle(
            failed.to_owned(),
            Entry::Failed("offline".to_owned()),
            loader.inner.discarded(failed),
        );
        loader.touch("https://example.invalid/0");
        loader.trim(&ctx, false, None);
        assert!(loader.has_copy("https://example.invalid/0"));
        assert!(!loader.has_copy("https://example.invalid/1"));
        assert!(loader.inner.entries.lock().unwrap().contains_key(failed));
        assert_eq!(loader.inner.added_bytes.load(Ordering::Relaxed), 0);
        assert!(!loader.note_texture(
            "https://example.invalid/0",
            "https://example.invalid/0",
            1024,
            1024
        ));
        assert_eq!(loader.inner.added_bytes.load(Ordering::Relaxed), 0);
        loader.evict(&ctx);
        assert!(!loader.inner.entries.lock().unwrap().contains_key(failed));
    }

    #[test]
    fn stalled_artwork_reserves_visible_slots_and_retries_without_orphaned_entries() {
        // This runtime never polls its tasks. Model arbitrarily slow I/O
        // without using the network or depending on scheduling.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let loader = ArtLoader::new(
            crate::http::plain_client(),
            runtime.handle().clone(),
            std::env::temp_dir(),
        );
        let ctx = egui::Context::default();
        for i in 0..10_000 {
            assert_eq!(
                loader.prefetch(&ctx, &format!("https://example.invalid/pre-{i}")),
                i < MAX_ART_JOBS - VISIBLE_RESERVE
            );
        }
        // Hold one slot ourselves so we can simulate a completion.
        let slot = loader.inner.jobs.clone().try_acquire_owned().unwrap();
        for i in 0..10_000 {
            let uri = format!("https://example.invalid/visible-{i}");
            assert!(matches!(
                loader.load(&ctx, &uri),
                Ok(BytesPoll::Pending { .. })
            ));
        }
        let last = "https://example.invalid/visible-9999";
        {
            let entries = loader.inner.entries.lock().unwrap();
            assert_eq!(entries.len(), MAX_ART_JOBS - 1);
            assert!(entries.contains_key("https://example.invalid/visible-0"));
            assert!(!entries.contains_key(last));
        }
        drop(slot);
        loader.load(&ctx, last).unwrap();
        assert!(loader.inner.entries.lock().unwrap().contains_key(last));
        assert_eq!(loader.inner.jobs.available_permits(), 0);
        loader.forget_all();
        assert!(loader.inner.entries.lock().unwrap().is_empty());
        drop(runtime);
        assert_eq!(loader.inner.jobs.available_permits(), MAX_ART_JOBS);
    }

    #[test]
    fn prefetching_starts_one_download_and_not_another() {
        let dir = std::env::temp_dir().join(format!("spotifast-prefetch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("a runtime to hand the loader");
        let loader = ArtLoader::new(
            crate::http::plain_client(),
            runtime.handle().clone(),
            dir.clone(),
        );
        let ctx = egui::Context::default();
        let url = "https://i.scdn.co/image/never-drawn";

        assert!(loader.prefetch(&ctx, url), "nobody has asked for it yet");
        assert!(!loader.prefetch(&ctx, url), "it is already on its way");

        // A scheme the loader does not answer for is refused outright, the
        // same as in `load`, and nothing is remembered about it.
        let local = "file:///tmp/cover.jpg";
        assert!(
            !loader.prefetch(&ctx, local),
            "not a URL this loader fetches"
        );
        assert!(
            !loader
                .inner
                .entries
                .lock()
                .expect("the entries")
                .contains_key(local),
            "a URI it cannot fetch was remembered anyway"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_accent_is_the_dominant_hue() {
        let mut image = image::RgbImage::new(16, 16);
        for (x, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = if x < 12 {
                image::Rgb([20, 120, 200])
            } else {
                image::Rgb([255, 255, 255])
            };
        }
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        let color = art_palette(&bytes).unwrap()[0];
        assert!(
            color[2] > color[0],
            "expected the blue field, got {color:?}"
        );
    }

    fn cover_png(image: &image::RgbImage) -> Vec<u8> {
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    /// The visualizer sweeps across a cover's own colours: the accent first,
    /// then each other hue it shows enough of, while a few stray pixels and a
    /// white border colour nothing.
    #[test]
    fn the_palette_holds_each_hue_the_cover_shows() {
        let (blue, red, stray) = ([20, 120, 200], [200, 40, 40], [40, 200, 60]);
        let image = image::RgbImage::from_fn(48, 48, |x, y| {
            image::Rgb(match (x, y) {
                (0..4, _) => [255, 255, 255],
                (47, 47) => stray,
                (4..32, _) => blue,
                _ => red,
            })
        });
        let palette = art_palette(&cover_png(&image)).unwrap();
        assert_eq!(palette.len(), 2, "{palette:?}");
        assert_eq!(hue(palette[0]), hue(blue), "{palette:?}");
        assert_eq!(hue(palette[1]), hue(red), "{palette:?}");
    }

    /// Shades of one hue are one colour, and so are a cover's greys: the
    /// visualizer would draw each the same.
    #[test]
    fn the_palette_counts_shades_of_one_hue_once() {
        let image = image::RgbImage::from_fn(48, 48, |x, _| {
            image::Rgb(match x {
                0..16 => [20, 120, 200],
                16..32 => [60, 150, 220],
                32..40 => [90, 90, 90],
                _ => [200, 200, 200],
            })
        });
        let palette = art_palette(&cover_png(&image)).unwrap();
        assert_eq!(palette.len(), 2, "{palette:?}");
        assert!(has_hue(palette[0]), "{palette:?}");
        assert!(!has_hue(palette[1]), "{palette:?}");
    }

    /// A cover with many hues gives the visualizer at most four.
    #[test]
    fn the_palette_holds_at_most_four_colours() {
        let hues = [
            [220, 40, 40],
            [220, 160, 40],
            [120, 220, 40],
            [40, 220, 200],
            [40, 80, 220],
            [180, 40, 220],
        ];
        let image = image::RgbImage::from_fn(48, 48, |x, _| image::Rgb(hues[x as usize / 8]));
        let palette = art_palette(&cover_png(&image)).unwrap();
        assert_eq!(palette.len(), PALETTE_COLOURS, "{palette:?}");
        assert!(art_palette(b"not an image").is_err());
    }

    /// #813: Spotify's CDN sometimes serves a cover's bytes as WebP: the
    /// same playlist can return a JPEG URL one time and a WebP URL the
    /// next. The decoder behind both the page tint and egui's image loaders
    /// must accept WebP, or every size of that cover shows the placeholder.
    #[test]
    fn webp_cover_bytes_tint_and_decode_through_the_image_loaders() {
        let image = image::RgbImage::from_pixel(16, 16, image::Rgb([20, 120, 200]));
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::WebP,
            )
            .expect("the image crate encodes WebP");
        let color = *art_palette(&bytes)
            .expect("a WebP cover decodes")
            .first()
            .expect("a WebP cover tints the page");
        assert!(
            color[2] > color[0],
            "expected the blue field, got {color:?}"
        );

        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotifast-art-webp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        let uri = "https://i.scdn.co/image/webp-cover";
        let payload: Arc<[u8]> = bytes.into();
        loader.inner.entries.lock().unwrap().insert(
            uri.into(),
            Entry::Ready {
                retained: payload.len(),
                bytes: Some(payload),
                last_used: Instant::now(),
            },
        );
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    match ctx.try_load_texture(uri, Default::default(), Default::default()) {
                        Ok(egui::load::TexturePoll::Ready { .. }) => break,
                        Ok(egui::load::TexturePoll::Pending { .. }) => {}
                        Err(error) => panic!("the WebP cover failed to decode: {error}"),
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await
            .expect("the WebP cover produces a texture");
        });
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn held<'a>(items: &[(&'a str, u64, usize)]) -> Vec<(&'a str, Instant, usize)> {
        let base = Instant::now();
        items
            .iter()
            .map(|(url, age_secs, bytes)| {
                (
                    *url,
                    base - std::time::Duration::from_secs(*age_secs),
                    *bytes,
                )
            })
            .collect()
    }

    /// Rule: nothing is let go of while it all fits. This is the case
    /// that matters: an evening of listening never reaches the budget,
    /// so no cover ever blinks out and back (#129).
    #[test]
    fn artwork_that_fits_is_all_kept() {
        let art = held(&[("a", 600, 1000), ("b", 300, 1000), ("c", 1, 1000)]);
        assert!(over_budget(art, 10_000).is_empty());
    }

    /// Rule: over the budget, the oldest go first, and only as many as
    /// it takes to fit.
    #[test]
    fn the_oldest_go_until_the_rest_fit() {
        let art = held(&[
            ("oldest", 900, 1000),
            ("middle", 600, 1000),
            ("newest", 1, 1000),
        ]);
        assert_eq!(over_budget(art, 2000), vec!["oldest"]);
    }

    #[test]
    fn enough_go_to_get_under_the_budget() {
        let art = held(&[
            ("oldest", 900, 1000),
            ("middle", 600, 1000),
            ("newest", 1, 1000),
        ]);
        assert_eq!(over_budget(art, 900), vec!["oldest", "middle", "newest"]);
    }

    #[test]
    fn closing_window_detaches_artwork_callbacks_and_does_not_retain_renderers() {
        let shell = Arc::new(fastframe_shell::Waker::default());
        let renderer = Arc::new(());
        let ctx = egui::Context::default();
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("lifetime"), renderer.clone()));
        shell.attach(&ctx);
        let repaint = Repaint(Some(Arc::downgrade(&shell))).callback(&ctx);
        shell.detach();
        drop(ctx);
        assert_eq!(Arc::strong_count(&renderer), 1);
        let reopened = egui::Context::default();
        shell.attach(&reopened);
        let notifications = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let calls = notifications.clone();
        reopened.set_request_repaint_callback(move |_| {
            calls.fetch_add(1, Ordering::Relaxed);
        });
        repaint();
        assert!(notifications.load(Ordering::Relaxed) > 0);
        shell.detach();
        drop(shell);
        repaint();
    }

    #[test]
    fn tray_drops_encoded_art_and_late_results_keep_only_one_marker() {
        let rt = artwork_test_runtime();
        let profile = crate::paths::TestProfile::new("hidden-images");
        let loader = artwork_test_loader(&rt, profile.dirs().cache);
        let bytes: Arc<[u8]> = Arc::from([42; 1024]);
        let settle = |i| {
            let url = format!("https://example.invalid/{i}");
            let token = loader.inner.discarded(&url);
            loader.inner.settle(
                url,
                Entry::Ready {
                    bytes: Some(bytes.clone()),
                    retained: bytes.len(),
                    last_used: Instant::now(),
                },
                token,
            );
        };
        settle(0);
        assert_eq!(Arc::strong_count(&bytes), 2);
        loader.window_gone();
        for i in 1..1001 {
            settle(i);
        }
        assert_eq!(Arc::strong_count(&bytes), 1);
        assert_eq!(loader.inner.entries.lock().unwrap().len(), 1);
        loader.forget_textures();
        assert!(loader.inner.entries.lock().unwrap().is_empty());
        settle(1002);
        assert_eq!(Arc::strong_count(&bytes), 2);
    }

    #[test]
    fn late_scale_does_not_fill_new_request_for_the_same_cover() {
        let mut state = Scaling::default();
        state.slots.insert("cover".into(), Slot::Working(7));
        state.slots.clear();
        state.slots.insert("cover".into(), Slot::Working(8));
        assert!(!state.complete("cover", 7, Err("stale".into())));
        assert!(state.complete("cover", 8, Ok(Arc::new(softened_test_image()))));
        assert!(matches!(
            state.slots.get("cover"),
            Some(Slot::Ready { result: Ok(_), .. })
        ));
    }

    #[test]
    fn cached_art_is_bounded_even_if_the_file_is_oversized() {
        let path =
            std::env::temp_dir().join(format!("spotirust-art-read-{}.bin", std::process::id()));
        std::fs::write(&path, b"small").unwrap();
        assert_eq!(read_cached_art(&path).unwrap(), b"small");
        std::fs::File::create(&path)
            .unwrap()
            .set_len(MAX_ART_BYTES as u64 + 1)
            .unwrap();
        assert!(read_cached_art(&path).is_none());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn preview_failure_metadata_stays_bounded() {
        let mut previews = SoftenedCovers::default();
        let ctx = egui::Context::default();
        for i in 0..1000 {
            previews.mark_failed(i.to_string());
            previews
                .ready_tx
                .send((i.to_string(), Err("offline".to_string())))
                .unwrap();
        }
        previews.receive_ready(&ctx);
        assert!(previews.failed.len() <= MAX_PREVIEW_FAILURES);
        assert!(previews.retry_at.len() <= MAX_PREVIEW_FAILURES);
    }

    #[test]
    fn artwork_maintenance_does_not_wait_for_a_file_rename() {
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, std::env::temp_dir());
        drop(loader.inner.discarded("retired"));
        let active = loader.inner.discarded("live");
        let writer = loader.inner.discards.lock().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let copy = loader.clone();
        let task = std::thread::spawn(move || {
            copy.evict(&egui::Context::default());
            copy.window_gone();
            copy.forget_textures();
            let _ = tx.send(());
        });
        let done = rx.recv_timeout(Duration::from_secs(5));
        drop(writer);
        task.join().unwrap();
        done.expect("window maintenance blocked on the writer");
        loader.inner.prune_generations();
        let generations = loader.inner.discards.lock().unwrap();
        assert_eq!(generations.len(), 1);
        assert!(Arc::ptr_eq(&generations["live"], &active));
    }

    #[test]
    fn closing_windows_releases_ready_markers_and_retired_generations() {
        let runtime = artwork_test_runtime();
        let profile = crate::paths::TestProfile::new("markers-test");
        let loader = artwork_test_loader(&runtime, profile.dirs().cache);
        let ctx = egui::Context::default();
        for b in 0..20 {
            for i in b * 500..(b + 1) * 500 {
                let url = format!("https://example.invalid/{i}");
                let token = loader.inner.discarded(&url);
                loader.inner.settle(
                    url.clone(),
                    Entry::Ready {
                        bytes: Some(Arc::from([1u8; 32])),
                        retained: 32,
                        last_used: Instant::now(),
                    },
                    token,
                );
                loader.note_texture(&url, &url, 64, 64);
                assert!(loader.release_bytes(&url));
            }
            loader.evict(&ctx);
            loader.forget_textures();
            assert!(loader.inner.entries.lock().unwrap().is_empty());
            assert!(loader.inner.discards.lock().unwrap().is_empty());
        }
    }

    /// Rule: an empty gallery asks nothing of anyone.
    #[test]
    fn nothing_held_lets_nothing_go() {
        assert!(over_budget::<&str>(Vec::new(), 0).is_empty());
    }

    fn retained_total(loader: &ArtLoader) -> usize {
        let encoded: usize = loader
            .inner
            .entries
            .lock()
            .expect("lock")
            .values()
            .map(|entry| match entry {
                Entry::Ready { retained, .. } => *retained,
                _ => 0,
            })
            .sum();
        let textures: usize = loader
            .inner
            .textures
            .lock()
            .expect("lock")
            .values()
            .flat_map(HashMap::values)
            .map(|copy| copy.bytes)
            .sum();
        encoded + textures
    }

    #[test]
    fn textures_without_source_entries_still_obey_the_budget() {
        let runtime = artwork_test_runtime();
        let loader = ArtLoader::new(
            crate::http::plain_client(),
            runtime.handle().clone(),
            std::env::temp_dir(),
        );
        let ctx = egui::Context::default();
        for index in 0..40 {
            let url = format!("https://example.invalid/{index}");
            loader.inner.entries.lock().unwrap().insert(
                url.clone(),
                Entry::Ready {
                    bytes: None,
                    retained: 0,
                    last_used: Instant::now(),
                },
            );
            loader.note_texture(&url, &scaled_uri(&url, 640), 640, 640);
            // Dropping the source for a reload need not drop scaled textures.
            loader.forget(&url);
        }
        assert!(retained_total(&loader) > HELD_BYTES);
        loader.evict(&ctx);
        assert!(retained_total(&loader) <= HELD_BYTES);
        assert!(retained_total(&loader) > 0);
        loader.window_gone();
        assert_eq!(retained_total(&loader), 0);
    }

    #[test]
    fn cover_budget_accounts_for_the_renderers_texture_layout() {
        assert_eq!(texture_bytes(32, 32, true), 131_072);
        assert_eq!(texture_bytes(128, 128, true), 131_072);
        assert_eq!(texture_bytes(129, 128, true), 196_608);
        assert_eq!(texture_bytes(640, 640, true), 640 * 640 * 4 + 65_536);
        assert_eq!(texture_bytes(32, 32, false), 32 * 32 * 4 * 4 / 3);
    }

    #[cfg(windows)]
    #[test]
    fn dx12_thumbnails_trigger_burst_eviction_and_reset_on_fallback() {
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, std::env::temp_dir());
        let ctx = egui::Context::default();
        let now = Instant::now();
        let painter = loader.clone();
        loader.set_dx12_textures(true);
        for i in 0..640 {
            let url = format!("https://example.invalid/{i}");
            loader.inner.entries.lock().unwrap().insert(
                url.clone(),
                Entry::Ready {
                    bytes: None,
                    retained: 0,
                    last_used: now - Duration::from_secs(640 - i),
                },
            );
            assert!(painter.note_texture(&url, &scaled_uri(&url, 32), 32, 32));
        }
        assert_eq!(retained_total(&loader), 80 * 1024 * 1024);
        let visible = "https://example.invalid/0";
        loader.touch(visible);
        loader.trim(&ctx, false, None);
        assert!(loader.has_copy(visible));
        assert!(!loader.has_copy("https://example.invalid/1"));
        assert_eq!(retained_total(&loader), HELD_BYTES);
        assert_eq!(loader.inner.textures.lock().unwrap().len(), 160);
        loader.window_gone();
        assert_eq!(retained_total(&loader), 0);
        loader.forget_textures();
        loader.set_dx12_textures(false);
        assert!(painter.note_texture(visible, &scaled_uri(visible, 32), 32, 32));
        assert_eq!(retained_total(&loader), texture_bytes(32, 32, false));
    }

    #[test]
    fn scrolling_frees_egui_handles_without_cancelling_other_sizes() {
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, std::env::temp_dir());
        loader.inner.dx12_textures.store(true, Ordering::Relaxed);
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        let scaler = Arc::new(loader.scaler());
        ctx.add_image_loader(scaler.clone());
        let image = Arc::new(egui::ColorImage::filled([32, 32], egui::Color32::WHITE));
        let mut ids = Vec::new();
        for i in 0..192 {
            let url = format!("https://example.invalid/{i}");
            let uri = scaled_uri(&url, 32);
            scaler.state.lock().unwrap().slots.insert(
                uri.clone(),
                Slot::Ready {
                    result: Ok(image.clone()),
                    asked: Instant::now(),
                },
            );
            let egui::load::TexturePoll::Ready { texture } = ctx
                .try_load_texture(&uri, COVER_TEXTURE, SizeHint::default())
                .unwrap()
            else {
                panic!("expected a texture")
            };
            ids.push(texture.id);
            forget_decoded(&ctx, &uri);
            loader.note_texture(&url, &uri, 32, 32);
            // A second size is loading or failed. Neither state should
            // exclude its existing thumbnail from accounting.
            let entry = if i % 2 == 0 {
                Entry::Pending(ArtUse::Display)
            } else {
                Entry::Failed("offline".to_owned())
            };
            loader.inner.entries.lock().unwrap().insert(url, entry);
        }
        ctx.tex_manager().write().take_delta().clear();
        let frame = Instant::now();
        for i in 0..32 {
            let url = format!("https://example.invalid/{i}");
            loader.note_texture(&url, &scaled_uri(&url, 32), 32, 32);
        }
        loader.trim(&ctx, false, Some(frame));
        let mut delta = ctx.tex_manager().write().take_delta();
        let freed = std::mem::take(&mut delta.free);
        delta.clear();
        assert_eq!(freed.len(), 32);
        assert!(ids[..32].iter().all(|id| !freed.contains(id)));
        assert_eq!(retained_total(&loader), HELD_BYTES);
        assert_eq!(loader.inner.entries.lock().unwrap().len(), 192);
        ctx.forget_all_images();
        let mut remaining = ctx.tex_manager().write().take_delta();
        let count = remaining.free.len();
        remaining.clear();
        assert_eq!(count, 160);
        assert_eq!(retained_total(&loader), 0);
    }

    #[test]
    fn resize_releases_intermediate_sizes_below_the_artwork_budget() {
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, std::env::temp_dir());
        let ctx = egui::Context::default();
        let url = "https://example.invalid/resize";
        loader.set_dx12_textures(true);
        for side in (256..=640).step_by(32) {
            loader.note_texture(url, &scaled_uri(url, side as u32), side, side);
        }
        let frame = Instant::now();
        {
            let mut textures = loader.inner.textures.lock().unwrap();
            for copy in textures.get_mut(url).unwrap().values_mut() {
                let (side, _) = copy.size.unwrap();
                copy.painted = frame - Duration::from_millis(u64::from(641 - side));
            }
        }
        loader.note_texture(url, &scaled_uri(url, 64), 64, 64);
        loader.note_texture(url, &scaled_uri(url, 640), 640, 640);
        let before = retained_total(&loader);
        assert!((ART_RECHECK_BYTES..HELD_BYTES).contains(&before));
        loader.trim(&ctx, false, Some(frame));
        let expected = [64, 608, 640];
        assert_eq!(
            retained_total(&loader),
            expected
                .iter()
                .map(|&s| texture_bytes(s, s, true))
                .sum::<usize>()
        );
        for side in expected {
            assert_eq!(
                loader.cached_scaled_uri(url, side as u32),
                Some(scaled_uri(url, side as u32))
            );
        }
    }

    #[test]
    fn a_frame_without_the_cover_does_not_prune_recent_sizes() {
        let frame = Instant::now();
        let url = "https://example.invalid/offscreen";
        let copies = [64, 256, 320]
            .into_iter()
            .map(|side| {
                (
                    scaled_uri(url, side),
                    PaintedCopy {
                        bytes: 1,
                        painted: frame - Duration::from_millis(u64::from(side)),
                        size: Some((side, side)),
                    },
                )
            })
            .collect();
        let mut textures = HashMap::from([(url.to_owned(), copies)]);
        assert!(superseded(&mut textures, Some(frame)).is_empty());
        assert_eq!(textures[url].len(), 3);
    }

    #[test]
    fn resizing_protects_only_the_sizes_used_in_the_last_frame() {
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, std::env::temp_dir());
        let ctx = egui::Context::default();
        let url = "https://example.invalid/resized";
        loader.inner.dx12_textures.store(true, Ordering::Relaxed);
        for side in (32..=1024).step_by(32) {
            loader.note_texture(url, &scaled_uri(url, side as u32), side, side);
        }
        let frame = Instant::now();
        {
            let mut textures = loader.inner.textures.lock().unwrap();
            for copy in textures.get_mut(url).unwrap().values_mut() {
                copy.painted = frame - Duration::from_millis(10);
            }
        }
        for side in [64, 1024] {
            assert!(!loader.note_texture(url, &scaled_uri(url, side as u32), side, side));
        }
        let before = retained_total(&loader);
        assert!(before > HELD_BYTES);
        loader.trim(&ctx, false, Some(frame));
        let after = retained_total(&loader);
        assert!(after <= HELD_BYTES, "resize held {after} of {before} bytes");
        let textures = loader.inner.textures.lock().unwrap();
        for side in [64, 1024] {
            assert!(textures[url].contains_key(&scaled_uri(url, side)));
        }
    }

    #[test]
    fn rapid_scroll_reclaims_recent_thumbnails_outside_the_frame() {
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, std::env::temp_dir());
        let ctx = egui::Context::default();
        loader.inner.dx12_textures.store(true, Ordering::Relaxed);
        let frame = Instant::now();
        for i in 0..640 {
            let url = format!("https://example.invalid/{i}");
            let uri = scaled_uri(&url, 32);
            let painted = if i < 600 {
                frame - Duration::from_micros(600 - i)
            } else {
                frame
            };
            loader.inner.entries.lock().unwrap().insert(
                url.clone(),
                Entry::Ready {
                    bytes: None,
                    last_used: painted,
                    retained: 0,
                },
            );
            loader.note_texture(&url, &uri, 32, 32);
            loader
                .inner
                .textures
                .lock()
                .unwrap()
                .get_mut(&url)
                .unwrap()
                .get_mut(&uri)
                .unwrap()
                .painted = painted;
        }
        let before = retained_total(&loader);
        loader.trim(&ctx, false, Some(frame));
        let after = retained_total(&loader);
        assert_eq!(after, HELD_BYTES, "scroll held {after} of {before} bytes");
        for i in 0..640 {
            assert_eq!(
                loader.has_copy(&format!("https://example.invalid/{i}")),
                i >= 480
            );
        }
    }

    #[test]
    fn a_full_screen_of_covers_survives_idle_then_releases_offscreen_copies() {
        let runtime = artwork_test_runtime();
        let loader = artwork_test_loader(&runtime, std::env::temp_dir());
        let ctx = egui::Context::default();
        let start = Instant::now() - Duration::from_secs(30);
        for i in 0..8 {
            let url = format!("https://example.invalid/{i}");
            loader.note_texture(&url, &url, 1024, 1024);
            loader
                .inner
                .textures
                .lock()
                .unwrap()
                .get_mut(&url)
                .unwrap()
                .get_mut(&url)
                .unwrap()
                .painted = start + Duration::from_millis(i);
        }
        loader.trim(&ctx, true, Some(start));
        assert_eq!(loader.inner.textures.lock().unwrap().len(), 8);
        assert!(retained_total(&loader) > HELD_BYTES);
        loader.trim(&ctx, true, Some(Instant::now()));
        assert!(retained_total(&loader) <= HELD_BYTES);
        assert!(loader.has_copy("https://example.invalid/7"));
    }

    #[test]
    fn large_covers_evict_using_texture_sizes() {
        let one = texture_bytes(640, 640, false);
        assert_eq!(one, 640 * 640 * 4 * 4 / 3);
        let jpeg = 50_000usize;
        let dir = std::env::temp_dir().join(format!(
            "spotifast-art-budget-{}-{}",
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("a runtime for eviction");
        let loader = ArtLoader::new(
            crate::http::plain_client(),
            runtime.handle().clone(),
            dir.clone(),
        );
        let now = Instant::now();
        for i in 0..40 {
            let url = format!("https://i.scdn.co/image/{i}");
            loader.inner.entries.lock().expect("lock").insert(
                url,
                Entry::Ready {
                    bytes: Some(Arc::from(vec![0u8; jpeg])),
                    last_used: now - Duration::from_secs(40 - i),
                    retained: jpeg,
                },
            );
        }
        let jpeg_total = retained_total(&loader);
        assert!(
            jpeg_total < HELD_BYTES,
            "JPEG-only covers must still fit the budget: {jpeg_total}"
        );
        for i in 0..40 {
            let url = format!("https://i.scdn.co/image/{i}");
            loader.release_bytes(&url);
            assert!(loader.note_texture(&url, &scaled_uri(&url, 640), 640, 640));
        }
        let before = retained_total(&loader);
        assert_eq!(before, 40 * one);
        assert!(
            before > HELD_BYTES,
            "640×640 cover textures must exceed the artwork budget: {before}"
        );
        let ctx = egui::Context::default();
        loader.evict(&ctx);
        let after = retained_total(&loader);
        assert!(
            after <= HELD_BYTES,
            "eviction must bring retained texture bytes under budget: after={after}"
        );
        assert!(
            after < before,
            "a long scroll of large covers must free memory: before={before} after={after}"
        );
        let entries = loader.inner.entries.lock().expect("lock");
        assert!(
            !entries.contains_key("https://i.scdn.co/image/0"),
            "the oldest scrolled-away cover must go first"
        );
        assert!(
            entries.contains_key("https://i.scdn.co/image/39"),
            "the cover just scrolled into view must stay"
        );
        drop(entries);
        assert!(
            !loader
                .inner
                .textures
                .lock()
                .expect("lock")
                .contains_key("https://i.scdn.co/image/0"),
            "its scaled copies go with it"
        );
        loader.forget_all();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scaled_cover_uris_round_trip_and_step_by_32_pixels() {
        let url = "https://i.scdn.co/image/ab67";
        let uri = scaled_uri(url, 96);
        assert_eq!(parse_scaled(&uri), Some((url, 96)));
        assert_eq!(parse_scaled(url), None, "the source itself is not scaled");
        assert_eq!(parse_scaled("bytes://cover#spotifast-px=96"), None);
        assert_eq!(cover_pixels(44.0), 64);
        assert_eq!(cover_pixels(64.0), 64);
        assert_eq!(cover_pixels(65.5), 96);
        assert_eq!(cover_pixels(0.0), 32);
    }

    #[test]
    fn cover_pixels_match_the_rgba_reference_for_opaque_and_transparent_art() {
        let rgba = image::RgbaImage::from_fn(256, 16, |x, y| {
            image::Rgba([255 - x as u8, y as u8, 193, x as u8])
        });
        let art = image::DynamicImage::from(rgba);
        for source in [art.to_rgb8().into(), art.to_luma8().into(), art] {
            let expected =
                egui::ColorImage::from_rgba_unmultiplied([256, 16], source.to_rgba8().as_raw());
            assert_eq!(into_cover_image(source), expected);
        }
    }

    /// A cover is scaled down with a filter that keeps fine detail, and
    /// never up.
    #[test]
    fn covers_are_scaled_down_to_their_pixels_and_never_up() {
        let stripes = image::RgbImage::from_fn(300, 150, |x, _| {
            if x % 2 == 0 {
                image::Rgb([0, 0, 0])
            } else {
                image::Rgb([255, 255, 255])
            }
        });
        let small = scaled(stripes.clone().into(), 60);
        assert_eq!(small.resolution(), [60, 30]);
        // Five stripes to a pixel average out to grey rather than landing on
        // whichever stripe a plain sample would hit.
        let [r, _, _, _] = small.pixels()[15 * 60 + 30].to_srgba_unmultiplied();
        assert!((100..=160).contains(&r), "{r}");
        let same = scaled(stripes.into(), 640);
        assert_eq!(same.resolution(), [300, 150]);
    }

    /// Averaging a large cover down before the Lanczos filter changes the
    /// picture by less than a level or two, on artwork full of fine lines
    /// and edges, and the copy is the size asked for.
    #[test]
    fn a_large_reduction_averages_first_for_the_same_picture() {
        let artwork = image::RgbImage::from_fn(640, 480, |x, y| {
            let line = ((x + 2 * y) / 3) % 7 < 2;
            let edge = x > 320 && y < 200;
            let shade = (x * 255 / 640) as u8;
            match (line, edge) {
                (true, _) => image::Rgb([255, 255, 255]),
                (false, true) => image::Rgb([200, 20, shade]),
                (false, false) => image::Rgb([shade, 60, 90]),
            }
        });
        let averaged = scaled(artwork.clone().into(), 64);
        assert_eq!(averaged.resolution(), [64, 48]);
        let direct = image::DynamicImage::from(artwork)
            .resize_exact(64, 48, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        let difference: f64 = averaged
            .pixels()
            .iter()
            .zip(direct.pixels())
            .map(|(averaged, direct)| {
                let averaged = averaged.to_srgba_unmultiplied();
                (0..3)
                    .map(|channel| {
                        (f64::from(averaged[channel]) - f64::from(direct[channel])).abs()
                    })
                    .sum::<f64>()
            })
            .sum::<f64>()
            / (64.0 * 48.0 * 3.0);
        assert!(difference < 2.0, "mean difference {difference}");
    }

    /// The same artwork wanted at two sizes, a library row's and a page
    /// header's: the row's copy, painted every frame, must not keep taking
    /// the bytes the header's copy is reloading from the disk, or the
    /// header stays blurry for good.
    #[test]
    fn a_second_size_of_painted_artwork_is_still_made() {
        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotifast-two-sizes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        ctx.add_image_loader(Arc::new(loader.scaler()));
        let url = "https://i.scdn.co/image/two-sizes";
        cached_png(&loader, url, [20, 30, 40]);
        let palette = crate::theme::Palette::dark();
        let small = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(32.0, 32.0));
        let large = egui::Rect::from_min_size(egui::pos2(100.0, 0.0), egui::vec2(64.0, 64.0));
        let made = |ctx: &egui::Context, pixels: u32| {
            let uri = scaled_uri(url, pixels);
            ctx.tex_manager()
                .read()
                .allocated()
                .any(|(_, meta)| meta.name == uri)
        };
        let frame = |ctx: &egui::Context, rects: &[egui::Rect]| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for rect in rects {
                    crate::ui::widgets::paint_cover(
                        ui,
                        &palette,
                        Some(url),
                        *rect,
                        6.0,
                        crate::theme::Icon::Music,
                        Some(&loader),
                    );
                }
            });
            output.textures_delta.clear();
        };
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                while !made(&ctx, 32) {
                    frame(&ctx, &[small]);
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                while !made(&ctx, 64) {
                    frame(&ctx, &[small, large]);
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await
            .expect("both sizes are made");
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A panel resized from one size to the next leaves the copy at the
    /// old size unpainted; it goes. Two sizes painted together, a row's and
    /// a page header's, both stay, even after the window has sat idle for
    /// minutes, as does a cover's only copy.
    #[test]
    fn copies_no_longer_painted_at_their_size_are_let_go() {
        let now = Instant::now();
        let copy = |ago: u64| PaintedCopy {
            bytes: 1,
            painted: now - Duration::from_secs(ago),
            size: None,
        };
        let resized = "https://i.scdn.co/image/resized";
        let shared = "https://i.scdn.co/image/shared";
        let alone = "https://i.scdn.co/image/alone";
        let idle = "https://i.scdn.co/image/idle";
        let mut textures: HashMap<String, HashMap<String, PaintedCopy>> = HashMap::new();
        textures.insert(
            resized.into(),
            HashMap::from([
                (scaled_uri(resized, 224), copy(30)),
                (scaled_uri(resized, 256), copy(0)),
            ]),
        );
        textures.insert(
            shared.into(),
            HashMap::from([
                (scaled_uri(shared, 64), copy(1)),
                (scaled_uri(shared, 224), copy(0)),
            ]),
        );
        textures.insert(
            alone.into(),
            HashMap::from([(scaled_uri(alone, 64), copy(600))]),
        );
        textures.insert(
            idle.into(),
            HashMap::from([
                (scaled_uri(idle, 64), copy(601)),
                (scaled_uri(idle, 288), copy(600)),
            ]),
        );
        assert_eq!(superseded(&mut textures, None), [scaled_uri(resized, 224)]);
        assert_eq!(textures[resized].len(), 1);
        assert_eq!(textures[shared].len(), 2);
        assert_eq!(textures[alone].len(), 1);
        assert_eq!(textures[idle].len(), 2, "painted together, then idle");
    }

    /// A new window's egui holds none of the old one's textures, so each
    /// copy counts as new again, and its decoded image is let go of again.
    #[test]
    fn a_new_window_starts_without_copies() {
        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotifast-new-window-{}", std::process::id()));
        let loader = artwork_test_loader(&runtime, dir.clone());
        let url = "https://i.scdn.co/image/window";
        let uri = scaled_uri(url, 64);
        assert!(loader.note_texture(url, &uri, 64, 64));
        assert!(!loader.note_texture(url, &uri, 64, 64));
        loader.forget_textures();
        assert!(!loader.has_copy(url));
        assert!(loader.note_texture(url, &uri, 64, 64));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_nearest_copy_has_the_pixels_asked_for_or_is_the_largest() {
        let url = "https://i.scdn.co/image/nearest";
        let copies = [64, 224, 320].map(|pixels| scaled_uri(url, pixels));
        let nearest_to = |pixels| nearest(copies.iter().map(String::as_str), pixels);
        assert_eq!(nearest_to(200), Some(copies[1].as_str()));
        assert_eq!(nearest_to(224), Some(copies[1].as_str()));
        assert_eq!(nearest_to(32), Some(copies[0].as_str()));
        assert_eq!(nearest_to(640), Some(copies[2].as_str()), "none is enough");
        assert_eq!(nearest(std::iter::empty(), 64), None);
    }

    /// The textures `shapes` are painted with, besides the font atlas.
    fn painted_textures(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::TextureId> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => rect.brush.as_ref().map(|brush| brush.fill_texture_id),
                egui::Shape::Mesh(mesh) => Some(mesh.texture_id),
                _ => None,
            })
            .filter(|texture| *texture != egui::TextureId::default())
            .collect()
    }

    /// The texture egui made of the copy at `uri`, once it has.
    fn texture_named(ctx: &egui::Context, uri: &str) -> Option<egui::TextureId> {
        ctx.tex_manager()
            .read()
            .allocated()
            .find(|(_, meta)| meta.name == uri)
            .map(|(texture, _)| *texture)
    }

    /// Paints frames until egui has made each of `uris`, painting `paint`.
    fn paint_until_made(
        runtime: &tokio::runtime::Runtime,
        ctx: &egui::Context,
        uris: &[String],
        mut paint: impl FnMut(&mut egui::Ui),
    ) {
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                while uris.iter().any(|uri| texture_named(ctx, uri).is_none()) {
                    let mut output = ctx.run_ui(egui::RawInput::default(), &mut paint);
                    output.textures_delta.clear();
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await
            .expect("the copies are made");
        });
    }

    #[test]
    fn revisiting_pages_reuses_their_egui_textures_until_eviction() {
        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotirust-revisit-{}", std::process::id()));
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        ctx.add_image_loader(Arc::new(loader.scaler()));
        let palette = crate::theme::Palette::dark();
        let urls = [
            "https://example.invalid/first",
            "https://example.invalid/second",
        ];
        let paint = |ui: &mut egui::Ui, url: &str| {
            crate::ui::widgets::paint_cover(
                ui,
                &palette,
                Some(url),
                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(32.0)),
                6.0,
                crate::theme::Icon::Music,
                Some(&loader),
            );
        };
        let visit = |url: &str| {
            let uri = scaled_uri(url, 32);
            paint_until_made(&runtime, &ctx, std::slice::from_ref(&uri), |ui| {
                paint(ui, url)
            });
            texture_named(&ctx, &uri).unwrap()
        };
        cached_png(&loader, urls[0], [1, 2, 3]);
        cached_png(&loader, urls[1], [4, 5, 6]);
        let original = urls.map(visit);
        for i in 0..40 {
            let page = i % 2;
            let frame = Instant::now();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| paint(ui, urls[page]));
            output.textures_delta.clear();
            assert_eq!(painted_textures(&output.shapes), [original[page]]);
            loader.trim(&ctx, true, Some(frame));
            assert_eq!(loader.byte_size(), 0);
            assert_eq!(retained_total(&loader), 2 * texture_bytes(32, 32, false));
        }
        // Simulate a very large visible header without allocating its pixels.
        let frame = Instant::now();
        loader.note_texture("header", "header", 2048, 2048);
        loader.trim(&ctx, true, Some(frame));
        assert!(urls.iter().all(|url| !loader.has_copy(url)));
        assert_ne!(visit(urls[0]), original[0]);
        assert_eq!(loader.byte_size(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn resizing_past_the_original_size_reuses_the_full_picture() {
        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotirust-full-cover-{}", std::process::id()));
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        ctx.add_image_loader(Arc::new(loader.scaler()));
        let url = "https://example.invalid/small";
        cached_png(&loader, url, [20, 30, 40]);
        let palette = crate::theme::Palette::dark();
        let paint = |ui: &mut egui::Ui, size: f32| {
            crate::ui::widgets::paint_cover(
                ui,
                &palette,
                Some(url),
                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(size)),
                6.0,
                crate::theme::Icon::Music,
                Some(&loader),
            );
        };
        let first = scaled_uri(url, 96);
        paint_until_made(&runtime, &ctx, std::slice::from_ref(&first), |ui| {
            paint(ui, 96.0)
        });
        let full = texture_named(&ctx, &first).unwrap();
        for side in (128..=1024).step_by(32) {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| paint(ui, side as f32));
            output.textures_delta.clear();
            assert_eq!(painted_textures(&output.shapes), [full]);
            assert!(
                loader.is_ready(url),
                "resize to {side} started another read"
            );
        }
        assert_eq!(loader.inner.textures.lock().unwrap()[url].len(), 1);
        // A small thumbnail still needs its own downsampled copy.
        paint_until_made(&runtime, &ctx, &[scaled_uri(url, 32)], |ui| paint(ui, 32.0));
        assert_eq!(loader.inner.textures.lock().unwrap()[url].len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A cover drawn at a new size shows its copy at the old one while the
    /// new copy is made, though the artwork's bytes are coming back from
    /// the disk for it, rather than the placeholder.
    #[test]
    fn a_cover_changing_size_keeps_its_picture_while_the_new_copy_is_made() {
        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotifast-resized-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        ctx.add_image_loader(Arc::new(loader.scaler()));
        let url = "https://i.scdn.co/image/resized";
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(128, 128, image::Rgb([20, 30, 40]))
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        std::fs::write(loader.inner.cache_path(url), encoded.into_inner()).unwrap();
        let palette = crate::theme::Palette::dark();
        let at =
            |size: f32| egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(size, size));
        let cover = |ui: &mut egui::Ui, size: f32| {
            crate::ui::widgets::paint_cover(
                ui,
                &palette,
                Some(url),
                at(size),
                6.0,
                crate::theme::Icon::Music,
                Some(&loader),
            );
        };
        let small = scaled_uri(url, 32);
        paint_until_made(&runtime, &ctx, std::slice::from_ref(&small), |ui| {
            cover(ui, 32.0)
        });
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| cover(ui, 64.0));
        output.textures_delta.clear();
        assert!(texture_named(&ctx, &scaled_uri(url, 64)).is_none());
        assert_eq!(
            painted_textures(&output.shapes),
            [texture_named(&ctx, &small).unwrap()],
            "the small copy stands in"
        );
        let middle = scaled_uri(url, 64);
        paint_until_made(&runtime, &ctx, std::slice::from_ref(&middle), |ui| {
            cover(ui, 64.0)
        });
        let previous = texture_named(&ctx, &middle).unwrap();
        let large = scaled_uri(url, 96);
        paint_until_made(&runtime, &ctx, std::slice::from_ref(&large), |ui| {
            cover(ui, 96.0)
        });
        // The middle size may have stood in during loading. Sweep after a
        // full frame drawn at the new size, then reverse without a reload.
        let frame = Instant::now();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| cover(ui, 96.0));
        output.textures_delta.clear();
        let retired = texture_named(&ctx, &small).unwrap();
        loader.trim(&ctx, true, Some(frame));
        assert!(texture_named(&ctx, &small).is_none());
        assert!(texture_named(&ctx, &large).is_some());
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| cover(ui, 64.0));
        let freed = output.textures_delta.free.contains(&retired);
        output.textures_delta.clear();
        assert!(freed);
        assert_eq!(painted_textures(&output.shapes), [previous]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A new song's cover still being made leaves the last song's showing.
    #[test]
    fn a_new_songs_cover_keeps_the_last_ones_place_until_it_is_made() {
        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotifast-next-song-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        ctx.add_image_loader(Arc::new(loader.scaler()));
        let [first, next] = [
            "https://i.scdn.co/image/first",
            "https://i.scdn.co/image/next",
        ];
        cached_png(&loader, first, [20, 30, 40]);
        cached_png(&loader, next, [200, 30, 40]);
        let palette = crate::theme::Palette::dark();
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(56.0, 56.0));
        let cover = |ui: &mut egui::Ui, url: &str| {
            crate::ui::widgets::playing_cover(ui, &palette, &loader, "bar", Some(url), rect, 6.0);
        };
        let shown = scaled_uri(first, 64);
        paint_until_made(&runtime, &ctx, std::slice::from_ref(&shown), |ui| {
            cover(ui, first)
        });
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| cover(ui, next));
        output.textures_delta.clear();
        assert_eq!(
            painted_textures(&output.shapes),
            [texture_named(&ctx, &shown).unwrap()],
            "the last song's cover stays"
        );
        paint_until_made(&runtime, &ctx, &[scaled_uri(next, 64)], |ui| {
            cover(ui, next)
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    fn png(rgb: [u8; 3]) -> Bytes {
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(64, 64, image::Rgb(rgb))
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        Bytes::Shared(Arc::from(encoded.into_inner()))
    }

    /// A fast scroll asks for many copies at once; only a few are made at
    /// a time.
    #[test]
    fn only_a_few_covers_are_scaled_at_once() {
        use egui::load::ImageLoader;
        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotifast-at-once-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        let scaler = loader.scaler();
        let uris: Vec<String> = (0..8)
            .map(|index| {
                let url = format!("https://i.scdn.co/image/scroll-{index}");
                cached_png(&loader, &url, [index * 20, 30, 40]);
                scaled_uri(&url, 32)
            })
            .collect();
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    let mut ready = 0;
                    for uri in &uris {
                        if let Ok(ImagePoll::Ready { .. }) =
                            scaler.load(&ctx, uri, SizeHint::default())
                        {
                            ready += 1;
                        }
                    }
                    let (workers, working) = {
                        let state = scaler.state.lock().unwrap();
                        let working = state
                            .slots
                            .values()
                            .filter(|slot| matches!(slot, Slot::Working(_)))
                            .count();
                        (state.workers, working)
                    };
                    assert!(workers <= SCALING_AT_ONCE, "{workers}");
                    assert!(working <= SCALING_AT_ONCE, "{working}");
                    if ready == uris.len() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await
            .expect("every copy is made in the end");
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A cover scrolled past before its turn is dropped rather than made,
    /// while one still asked for is made. Asked for again, the dropped one
    /// is made too.
    #[test]
    fn a_copy_nobody_asks_for_any_more_is_not_made() {
        use egui::load::ImageLoader;
        let runtime = artwork_test_runtime();
        let ctx = egui::Context::default();
        let scaler = CoverScaler::new(runtime.handle().clone());
        let [gone, shown] = [
            scaled_uri("https://i.scdn.co/image/gone", 32),
            scaled_uri("https://i.scdn.co/image/shown", 32),
        ];
        {
            let mut state = scaler.state.lock().unwrap();
            let waiting = |ago: Duration| Slot::Waiting {
                asked: Instant::now() - ago,
                bytes: png([20, 30, 40]),
                pixels: 32,
            };
            state.slots.insert(gone.clone(), waiting(SCALING_STALE * 2));
            state.slots.insert(shown.clone(), waiting(Duration::ZERO));
            state.workers = 1;
        }
        scale_waiting(Arc::downgrade(&scaler.state), || ctx.request_repaint());
        let state = scaler.state.lock().unwrap();
        assert!(!state.slots.contains_key(&gone), "dropped, not made");
        assert!(matches!(
            state.slots.get(&shown),
            Some(Slot::Ready { result: Ok(_), .. })
        ));
        assert_eq!(state.workers, 0, "the worker is done");
        drop(state);

        let dir =
            std::env::temp_dir().join(format!("spotifast-asked-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        cached_png(&loader, "https://i.scdn.co/image/gone", [20, 30, 40]);
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                while !matches!(
                    scaler.load(&ctx, &gone, SizeHint::default()),
                    Ok(ImagePoll::Ready { .. })
                ) {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await
            .expect("asked for again, it is made");
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A copy made after its cover left the screen, which no frame asks
    /// for, is let go of at the end of a pass; one just made, or asked for,
    /// is kept for egui to make its texture.
    #[test]
    fn a_made_copy_nobody_asks_for_is_let_go() {
        use egui::load::ImageLoader;
        let runtime = artwork_test_runtime();
        let scaler = CoverScaler::new(runtime.handle().clone());
        let made = |ago: Duration| Slot::Ready {
            result: Err("made".to_string()),
            asked: Instant::now() - ago,
        };
        let [gone, fresh] = [
            scaled_uri("https://i.scdn.co/image/gone", 32),
            scaled_uri("https://i.scdn.co/image/fresh", 32),
        ];
        {
            let mut state = scaler.state.lock().unwrap();
            state.slots.insert(gone.clone(), made(SCALING_STALE * 2));
            state.slots.insert(fresh.clone(), made(Duration::ZERO));
        }
        scaler.end_pass(1);
        let state = scaler.state.lock().unwrap();
        assert!(!state.slots.contains_key(&gone));
        assert!(state.slots.contains_key(&fresh));
    }

    /// The scaler makes the copy off the UI thread from the artwork
    /// loader's bytes, and holds it only until it is forgotten.
    #[test]
    fn the_scaler_makes_a_copy_from_the_artwork_loader() {
        use egui::load::ImageLoader;
        let runtime = artwork_test_runtime();
        let dir = std::env::temp_dir().join(format!("spotifast-scaler-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let loader = artwork_test_loader(&runtime, dir.clone());
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(loader.clone()));
        let scaler = loader.scaler();
        let url = "https://i.scdn.co/image/scaled";
        cached_png(&loader, url, [20, 30, 40]);
        let uri = scaled_uri(url, 32);
        assert!(matches!(
            scaler.load(&ctx, url, SizeHint::default()),
            Err(LoadError::NotSupported)
        ));
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    match scaler.load(&ctx, &uri, SizeHint::default()) {
                        Ok(ImagePoll::Ready { image }) => {
                            assert_eq!(image.resolution(), [32, 32]);
                            break;
                        }
                        Ok(ImagePoll::Pending { .. }) => {}
                        Err(error) => panic!("{error}"),
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await
            .expect("the scaled copy is made");
        });
        assert_eq!(scaler.byte_size(), 32 * 32 * 4);
        scaler.forget(&uri);
        assert_eq!(scaler.byte_size(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn releasing_bytes_reloads_from_disk_off_the_ui_thread() {
        use egui::load::BytesLoader;
        use std::time::Duration as StdDuration;

        let dir = std::env::temp_dir().join(format!(
            "spotifast-art-reload-{}-{}",
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("a runtime for disk reload");
        let loader = ArtLoader::new(
            crate::http::plain_client(),
            runtime.handle().clone(),
            dir.clone(),
        );
        let url = "https://i.scdn.co/image/reload";
        let path = loader.inner.cache_path(url);
        std::fs::create_dir_all(path.parent().expect("cache dir")).expect("cache dir");
        std::fs::write(&path, b"\xff\xd8\xff jpeg-ish").expect("cached jpeg");
        loader.inner.entries.lock().expect("lock").insert(
            url.to_string(),
            Entry::Ready {
                bytes: None,
                last_used: Instant::now(),
                retained: 0,
            },
        );
        let ctx = egui::Context::default();
        let first = loader.load(&ctx, url).expect("load");
        assert!(
            matches!(first, BytesPoll::Pending { .. }),
            "disk reload must not block the UI thread"
        );
        let deadline = Instant::now() + StdDuration::from_secs(2);
        loop {
            std::thread::sleep(StdDuration::from_millis(20));
            match loader.load(&ctx, url) {
                Ok(BytesPoll::Ready { .. }) => break,
                Ok(BytesPoll::Pending { .. }) if Instant::now() < deadline => continue,
                _ => panic!("reload did not finish"),
            }
        }
        loader.forget_all();
        assert!(loader.inner.entries.lock().expect("lock").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
