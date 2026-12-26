# Desktop parity roadmap

Windows x64 · [Beta 2.1 baseline](https://github.com/rstarway/Spotirust/tree/6b730db) · 18 December 2026

A listener switching clients should find a familiar control in the expected place, get the expected result and return to the same position. Track visual fidelity and behavior separately. An accurate screenshot alone cannot establish that a feature works.

Start with the [screen and interaction inventory](desktop-inventory.md) for individual test paths. The [motion study](desktop-motion.md) covers the right rail, Home paging, artist layout, metadata and keyboard conflicts.

## Development since Beta 2.1

The comparison tables describe the published baseline. [The Windows beta checklist](../TASKS.md#windows-beta-checklist) tracks which changes are in the current source.

| Area | In the current source | Still to verify |
| --- | --- | --- |
| Catalog | The seven failures from the follow-up audit now have permanent tests. Search categories fail independently. Refreshes retain valid rows and reject stale responses. | Cold-cache behavior on a live account with partial results or quota errors. |
| Setup | The installer checks the target before replacing files. Compatible installed copies can quit from the tray on request. | A complete signed update and relaunch. Through Beta 2.1 users still need to quit from the tray once. |
| Home and Now Playing | Responsive shortcuts, a personalized heading, arrow paging, Show all grids, edge fades, a right rail and separate link, save, artist and credits actions. | Paired keyboard, touchpad, mixed-DPI and frame-time checks. |
| Track details | The source, album, artist links, track menu and cover viewer have separate targets. Credits offer follow controls for named artists. The lyric preview expands below its seek targets. The About card shares the artist page’s badge and shows up to three lines of the biography. | Check live responses for contributor roles, tour listings and video availability. Expanded credits include cached label and rights information. Local playback preserves supplied roles, including composer. Instrument and songwriting credits still need a source. |
| Podcasts | Browse filters follow the selected category. Episode rows reserve menu space and avoid copying whole lists. Refreshes respect pending removals. The podcast grid keeps unclassified shows visible and skips confirmed audiobooks. | Check a partial library on a second account and compare the continuation and offline states. |
| Public profiles | The avatar menu opens your profile. Names in Listening activity link to public profiles. The avatar controls the song. The playlist filter searches loaded cards and survives a catalog retry. The profile keeps its header and follower counts when Spotify omits playlists. On a failed read, the owner can see a preview of public playlists from their library. | Compare partial and empty profiles across a reconnect. Check that the signed-in user's private lists and followed playlists stay out of public results. |
| Artist releases | The Music shelf retains the order of up to ten popular releases from the artist overview. When the ranking is missing, the shelf uses the regular catalog. Show all opens the grid with compilations and appearances. | Check artists with and without a ranking on a live account. Compare the order, EP labels and missing dates. |
| Artist | Wide artist photos end above the tinted action row. The badge links to [Spotify’s verification guide](https://support.spotify.com/article/verified-by-spotify/) when the artist overview explicitly confirms verification. About shows gallery photos, listener count, biography, world rank and top cities when available. The shop sits beside or below the photo. Featured on, Artist playlists and Discovered on use available cards from the artist overview. The liked card stacks below Popular on narrow pages. | [Live catalog checks](testing.md#signed-in-catalog-check) returned both badge states and biographies. Check incomplete responses and the transition between monitors. |
| Playlist controls | Search, sort by artist and other columns, ascending and descending order and a reset to custom order. Date comparisons use absolute instants. Unknown dates stay last. | Compare live collaborative playlists, keyboard navigation and very long translations. |
| Playlist layout | Landscape art with known dimensions can fill the page above the controls. Compact views keep the square cover. The cover viewer uses the square image when available. Timings require a complete set of known durations. | Confirm which live editorial playlists supply a separate photo. One editorial playlist with a wide Desktop header supplied four square files through the saved library. The measured sizes were 64, 300, 640 and 640 pixels per side. Look for an independent photo before changing the layout fallback. |
| Playlists and profiles | Session headers now read dedicated desktop artwork separately from square covers. Larger profile reads preserve existing card order and append unique public playlists before falling back to the catalog. | Two live editorial lists supplied 2660 × 1496 images. The Spotify profile grew from 84 to 147 cards. The advertised total changed with the requested limit. Verify other markets and profiles. |

### Checking the artist page

Use the demo build with `--demo --demo-page artist:art0 --demo-show artist-banner,now-credits`. Add `,light` to the last argument to check the light theme. Omit `artist-banner` to compare a portrait with no verification metadata. At 1024 × 738, check the text under the name, open the track menu and expand the lyrics. At 2559 × 1386, scroll the photograph past the top of the page and check the color under the controls. Repeat with a real artist before release.

## Latest review

The [follow-up audit](desktop-followup.md) includes seven reproducible regression tests, an observed discography limit and a 1,000-cycle stress run. Check the [catalog](parity-catalog.md), [Windows lifecycle](parity-windows.md) and [accessibility](parity-accessibility.md) findings before release.

The [Windows walkthrough](desktop-walkthrough.md) records the paired playlist and filter checks, menu differences and a process snapshot. Use the [visual targets](parity-visual.md), [data review](parity-data.md) and [resource checks](parity-performance.md) together when implementing each stage.

## What we compared

The reference set includes two 2560 × 1440 captures and a live Russian-language Spotify Desktop session (Store package 1.309.2055.0, roughly 1442 × 867). Spotirust observations include Beta 2 at 1488 × 848 and Beta 2.1 at about 1843 × 848. These are different window sizes. Dimensions are approximate physical pixels in the captures. Source constants use logical points. Calibrate DPI, zoom and pane widths before measuring errors. Data, experiments and content availability can vary between accounts.

**Paired** means both clients were observed, possibly on different builds or content. **Source** means at least one side still needs a live comparison. **Pending** means the interaction or data contract still needs verification. No playback, device transfer, account changes or library writes were part of the comparison. Three additional stills and a 60 fps clip establish the panel geometry and approximate entry timing. Carousel click timing remains unverified.

## Highest-impact differences

| Surface | Desktop reference | Spotirust baseline | First change to verify |
| --- | --- | --- | --- |
| Window | About 64 px header, 8 px gaps, 80 px player. At 2560 px the two side panels are about 420 px each. | Custom header 56 pt, standard 64 pt, player 80 pt. Shared 24 pt gutter and 1425 pt center content cap. | Align optical centers and drag regions. Let each page set gutters. Keep side widths adjustable. |
| Home | At 1690 px center width, 40 px gutters, four columns of 80 px shortcuts, 12 px gaps. At 570 px, two columns of 48 px tiles, 8 px gaps. | Fixed 48 pt tile and 8 pt gap. Four columns already fit at 600 pt. | Derive size from available center width. Keep the compact layout. |
| Home shelves | Personalized heading, Show all, about 172 px art and 24 px between covers on wide screens. | Generic heading, 172 pt card including padding and 148 pt art. | Separate Home sizing from search and grids. Make Show all a destination with Back support. |
| Editorial playlist | The same liminal photo fills roughly 1690 × 558 and 570 × 347. Text sits at bottom left. The tint continues behind actions. | Square cover beside the title. Header metadata can be incomplete. | Use dedicated landscape art with responsive crop. Preserve a square mode for ordinary covers. |
| Library | Create pill, expand button, filters, search and sort on their own row. About 48 px art and 64 px rows. | Multiple icons squeezed into the heading, sort pill below. | Match hierarchy and row states while retaining folders, pins, grid and rail. |
| Artist | Radiohead has a wide photo, name, verification and monthly audience. In a narrow column the liked collection follows Popular. | The first attempt failed. Retry loaded popular tracks. Below 900 pt the liked count is forced to zero in artist.rs. | Keep useful partial results, stack the liked card and verify the source of each badge. |
| Queue and lyrics | Queue and history are underlined tabs. Opening lyrics keeps the queue on the right, with oversized lyrics across the rest of the window. | Pill tabs, denser rows. Opening lyrics replaces the queue with a narrow lyric panel. | Make lyrics a main view independent of the right panel. Restore the previous view on close. |
| Profile | Prominent name, avatar, public playlist count, followers, following, follow menu and separate shelves. | Avatar fixed in 2.1. Public playlist cards and a local filter. The session request asks for up to 100. | Preserve the filter, distinguish total from loaded count, add navigation and real pagination when supported. |
| Now Playing | Context title, artwork or video, long title movement, colored lyric preview and contextual cards. | Square cover, truncated title and compact preview. The context heading differed from the queue source during one observation. | Check context identity using the same paused session. Verify before treating a different label as stale. |

## Delivery sequence

### 0 · Make comparison reproducible and remove upgrade blockers

- Keep anonymized fixtures for long names, no photo, partial data, empty and large libraries. Create paired captures at identical client size, zoom, locale, panel widths and scroll positions. Mask variable content. Keep private captures and account identifiers out of Git.
- Reproduce the manual Beta 2 → 2.1 upgrade with a live tray process. Closing the window left the executable locked and Setup reported DeleteFile error 5. Full exit released it. Investigate a cooperative quit request to the exact installed instance, wait for settings to flush, then verify the lock is released before replacing files. Offer a safe retry on timeout. Never terminate unrelated copies or skip a locked executable.
- Exercise manual and automatic installation separately, including a non-default directory, busy client, failed download, bad signature, interrupted setup, rollback, restored shortcuts and a single uninstall entry. The signed update was downloaded by a test client. The interactive upgrade required intervention. Automatic end-to-end restart remains pending.
- Reproduce the first Radiohead failure with a cold cache, delayed HTTP response, partial metadata and retry. Record only route, latency, status class and cache hit. Distinguish timeout, quota, offline and incomplete data. A failed secondary request must leave loaded sections visible.

**Exit check** — one matching before/after pair for each reference route, documented error recovery, and a tray upgrade that completes without killing a process by hand. See [Windows testing](testing.md).

### 1 · Shared layout, typography, icons and motion

- Start in `src/theme.rs`, `src/ui/mod.rs`, `topbar.rs`, `sidebar.rs`, `widgets.rs` and `app_menu.rs`. Measure text baselines, weights, spacing, focus rings, radii, tooltips and shadow opacity. Preserve snap, drag, double-click maximize, keyboard focus and compact rail behavior.
- Compare Home, search, browse, notifications, friends, profile and system controls as one row. The reference Home control is about 48 px with a filled active glyph. Spotirust uses a 44 pt circle. Check centering with Back/Forward, a download indicator and long text.
- Inventory normal, hovered, pressed, selected, focused and disabled glyphs. Prioritize library, create, sort, play/pause, shuffle, repeat, saved, lyrics, devices, queue and volume. Use original vector artwork with consistent optical weight. Keep the click target fixed during scaling.
- Measure transitions using time-stamped frames at 60 and 120 Hz. The current defaults are 120 ms in `motion.rs`, a 140 ms reveal from 72% opacity in `ui/transition.rs` and a 150 ms Home hover. Compare entry, exit and interrupted reversal for tiles, panel resize, menus, scrollbar fade, sticky titles and background tint. Respect reduced motion. Stop redraws when settled.

**Exit check** — proposed tolerance of two logical pixels for shell anchors at calibrated sizes. No extra layout jump when artwork arrives, no input delay after a quick reversal, no invisible menu hit regions. Test keyboard navigation and 100 repeated menu openings.

### 2 · Home, playlists and library

1. Build responsive shortcut rows and shelf cards. Match hover tint, trailing play button, two-line truncation, edge fades and scroll arrows. Preserve horizontal position through Show all → album → Back. Keep card navigation separate from playback.
2. Inspect permitted playlist metadata for landscape art, visibility, owner photo, saves, total tracks and duration. `src/session_reads.rs::header` provides the cover and count. Web metadata can supply `followers.total`. Preserve available values through merges and distinguish zero from unknown. Cache by account, ID and revision. Reject late answers after navigation.
3. In `src/ui/collection.rs`, order the header as visibility, title, linked description, clickable owner, saves, count and time. Use localized grouping and plurals. The reference changed from 1,909,740 to 1,909,743 saves between observations. Use those numbers only for tests. The same 109-track example showed 4 h 57 min. Prefer a trusted total for the matching revision. Otherwise sum complete rows only. Avoid loading an entire catalog for a label.
4. Match search reveal, sort/view dropdown, action spacing, row hover, multi-selection and sticky title. Hide album and date columns progressively. Preserve editing, drag reorder, collaboration, duplicate confirmation and enlargement. Keep controls for unsupported operations out of the action row.
5. Check list, grid, compact and collapsed library, pinned items, folders, custom order, active playback marker and remembered widths. Test a long localized sort label and a filtered drag.

**Exit check** — navigate Home → playlist → owner → another playlist → Back twice. Verify selection, scroll, filter, source and playback position. Repeat for a private playlist, missing banner, no avatar, unavailable tracks and failed optional metadata.

### 3 · Artists, albums, profiles and discovery

- In `ui/artist.rs`, keep Popular and liked tracks side by side when space allows and stack them otherwise. Use a short Music shelf with popular releases, albums, singles and EPs. Move the complete filtered grid into Show all. Preserve compilations and appearances. Compare header collapse, latest release, related artists, biography and listener formatting. Never infer verification from a photo.
- In `ui/collection.rs`, compare the same album ID and edition. The sampled albums were the original OK Computer and the expanded OKNOTOK edition. Their track counts and durations are not comparable. Check compact art, artist avatar, year, seconds for shorter releases, disc separators, credits, editions and copyright footer.
- In `ui/search.rs`, replace generic keyword-only navigation with working category pages where available. The reference Browse view showed illustrated tiles, then a separate podcast category page. Compare recent searches, top result, keyboard selection, result tabs, empty state and Back. Test profile links independently of display-name search.
- Validate follower and following totals and permitted follow actions before exposing them. Keep the loaded-playlist filter separate from global people search.

**Exit check** — artist → Music → Show all → album → artist and search → profile → playlist restore the expected page, tab and scroll. Test switched accounts, no history and a delayed response for the previous artist.

### 4 · Player, queue, lyrics and secondary panels

- Coordinate `ui/player_bar.rs`, `now_playing.rs`, `lyrics.rs`, `queue.rs`, `friends.rs` and `devices.rs`. Define which views replace the center, which share the right panel and where focus returns after Escape. Keep the queue available with lyrics.
- Compare cover size, save feedback, time labels, scrub preview, hover handles, volume and active indicators. Align the Connect footer with the actual selected output. Browsing, restoring a window or opening a link must never start playback or transfer devices.
- Match queue grouping, current song, next source, manually queued entries, history and drag target. Verify duplicate tracks and changes from another client. Compare preview lyrics, synced text, manual scroll and return to current line, seek, missing lyrics, artist card and credits.
- Review fullscreen, mini player, media keys, tray menu and taskbar controls. Validate with isolated playback fixtures first. Require an explicitly selected local output for live sound tests.

**Exit check** — open queue, show lyrics, close lyrics and return to the same album without losing queue position. Repeat on pause, missing lyrics and disconnected device.

### 5 · Remaining destinations and capabilities

The inventory follows all 19 variants of `src/model.rs::Page`. A source review establishes available code paths. It does not certify a live match.

| Route | Evidence | Review or remaining work |
| --- | --- | --- |
| Home | Paired | Responsive shortcuts, personalized headings, Show all, visible browse filters |
| HomeSection | Demo | Open Made for You, Top Mixes, Recent and Top Artists as grids. Check keyboard focus and the return position. |
| TopSongs | Source | Compare profile top tracks, time range and private listening history boundaries |
| NewReleases | Source | Compare notification feed versus followed-artist releases, dates, partial failures and track links |
| Search | Source and reference Browse | Compare category navigation, results, recent queries and people search availability |
| LikedSongs | Paired | Reference included user avatar, total time and a scrollable mood/genre row. Verify external saves and removals, partial caches and sort order |
| LikedByArtist | Demo | Compare the local search, sorting and playback order with the full Liked Songs view. |
| Albums | Source | Review library grid, sort, filter, empty and saved-state transitions |
| Artists | Source | Review followed artist grid, unfollow feedback and return from detail |
| Podcasts | Source and live observations of different entry points | Separate podcast discovery from followed shows. Verify Home and Browse independently |
| Episodes | Source | Saved and unfinished episodes, resume position and unavailable media |
| Playlist | Paired | Test editorial, ordinary, collaborative, personalized, empty and owner-editable layouts |
| Album | Paired, different editions | Recheck same edition, multiple discs and album footer |
| Artist | Paired | Retry behavior, verification, monthly audience, liked collection and nested discography |
| User | Paired | Owner avatar confirmed in 2.1. Compare social counts, pagination, own profile and privacy |
| Show | Source | Show detail, following, episode filtering, publisher links and expanded descriptions |
| Radio | Source | Check seeds, recommendations, unavailable stations and return to source |
| Queue | Paired panel | Check full page, history, reorder and coexistence with lyrics |
| Settings | Both settings pages inspected | Compare search results and grouping. Keep links, updates and advanced controls discoverable |

**Outside the page enum** — compare login, loading, cancelled sign-in, offline recovery, notifications, friends, profile menu, keyboard shortcuts, command palette, context menus, playlist dialogs, cover viewer, toasts, output chooser, equalizer, update prompts and uninstall. Use disposable profiles for account and destructive scenarios. Keep additional Spotirust features accessible without crowding the default layout.

**Pending service checks** — verify eligibility, permitted data and playback support separately for audiobooks, DJ, video, animated artwork, previews, offline downloads, events, group sessions, social subscriptions and personalized filters. For each, record supported, partial, unavailable or unverified by account and region. Supply a working destination or omit the entry. No fabricated statistics, Premium workarounds, DRM bypasses or unofficial audio sources.

### 6 · Languages and accessibility

The installed picker under Settings → Appearance → Language was inspected through its last row. System is a preference. There are 17 locales including English. The remaining choices require scrolling, with a subtle scrollbar. Make the overflow visible, allow type-ahead and open near the selected item.

- The 16 catalogs under `assets/i18n` each matched 943 distinct context and message ID pairs with nonempty, non-fuzzy translations in a static check. This says nothing about text outside the template, translation quality or glyph coverage.
- Move direct Russian/English branches in `ui/collection.rs`, `search.rs`, `settings.rs`, `login.rs` and `topbar.rs` into gettext. Regenerate the template, compare placeholders and plural forms and test language persistence. Include installer and updater strings in a separate inventory.
- Exercise English, German, Spanish, French, Italian, Dutch, Polish, Brazilian and European Portuguese, Swedish, Turkish, Russian, Ukrainian, Japanese, Korean and both Chinese scripts. Check fallback fonts, mixed-direction titles, narrow menus, text scaling, high contrast, screen-reader labels and keyboard-only operation.

**Exit check** — all picker choices can be reached and restored. Every new user-visible string has a translation path. Missing keys and clipped controls are reported per locale.

### 7 · Release review

Run the [Windows suite](testing.md) with `--no-default-features`. Check minimum window, 1280 × 800, 1440 × 900, 1920 × 1080, 2560 × 1440 and 3840 × 2160 at representative 100%, 125%, 150% and 200% scales. Include dark and light themes, reduced motion, narrow center, maximized, mixed-DPI monitor move and restored tray state.

Measure warm and cold navigation, input-to-first-frame, p95 and p99 frame times, dropped frames, idle wakeups, private working set, commit and GPU textures on the same machine and fixtures. Repeat Home → artist → album → playlist → profile 30 times, then 20 tray restores. Compare with a fresh 2.1 baseline and [historical measurements](performance.md). Investigate continued growth after warmup and any idle animation loop. Do not mask growth with forced working-set trimming.

Publish a review table with the reference build, candidate commit, route, state, evidence, remaining difference, severity and retest result. Block shipment on data loss, broken upgrades, wrong-device playback, private-data exposure, inaccessible core navigation or sustained resource growth. List unresolved service differences in the release notes.
