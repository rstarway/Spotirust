# Spotirust tasks

## 0.3.0

- [x] Handle missing profile shelves without requesting the retired user-playlists endpoint with a personal registration. Keep private and followed rows out of the fallback.
- [x] Reuse the listener’s charts on their own profile and refresh playlist details after edits. Keep the charts out of other profiles.
- [x] Copy profile links, refresh public playlists, and open the correct card menu from a profile.
- [x] Keep follower and following counts available when Spotify omits the public shelf. Skip unknown statistics.
- [x] Open followers and following from the profile header, search loaded names, and navigate to an artist or listener. Validate both lists on a signed-in session.
- [x] Restore the filtered connections list after opening another listener. Drop the saved list in the tray and on account reset.
- [x] Find loaded profiles and playlist owners from Search. Distinguish matching names by ID.
- [x] Open a known owner from the playlist card menu, retain connections during edits and suppress paging while offline.
- [x] Preview verified public playlists from the current library on a failed own-profile read. Keep explicit empty responses empty.
- [x] Preserve the last reported count and visible library preview across retries. A successful response may replace either with an empty result.
- [x] Resolve a missing playlist owner on demand using playlist metadata. Ignore replies after navigation, disconnect or account reset.
- [x] Add an opt-in profile check that distinguishes a verified zero, public cards and an incomplete response. Exercise the library preview filter without printing account data.
- [x] Refresh an expanded profile at its last successful size. Keep previous cards while the library skips hidden pages.
- [x] Stop offering catalog expansion when another listener’s profile has exhausted the session results and no shared grant is available.
- [x] Retry an interrupted follower or following list once when the session and network recover. Preserve the active search.
- [x] Keep the previous shelf if the last catalog page contains only unusable records or ends before the reported total with no visible cards.
- [x] Check the signed-in listener’s Web fallback without rotating the running player’s grant. Verify the owner and visibility of each returned card.
- [x] Verify that stable players stay on stable releases and preview players can upgrade to later previews and the final release.
- [x] Verify that the installed update preserves six preferences on its first normal exit in a disposable Windows profile.
- [x] Check the tray icon in Explorer before closing the sign-in window and after the process exits.
- [ ] Verify empty and populated profiles on two signed-in accounts using the [profile checks](docs/testing.md#profile-checks).
- [x] Recover alternate album editions from the artist’s release groups. Preserve them across Web catalog pagination and verify the original, deluxe and anniversary editions in Albums and All.
- [x] Use the gallery photo for About, show the reported audience and rank, and place the artist shop alongside or below the photo. Keep the biography expandable.
- [x] Add artist picks, top cities, followers and tour dates to artist details. Show the next two concerts in Now Playing.
- [x] Read playlist sections and the artist gallery from the existing overview. Skip unavailable items.
- [x] Label partial artist sections with the available and reported totals. Expand only the cards received.
- [ ] Load additional artist playlists if Spotify supplies a continuation. The sampled overview has only items and a total. [Get Artist](https://developer.spotify.com/personal/documentation/web-api/reference/get-an-artist) does not document playlist paging.
- [x] Open a current concert URL returned by the artist overview in a browser. Test the outgoing click separately in the demo.
- [x] Keep the Now Playing source and song on one line. Check movement, keyboard focus, resting power use and both panel widths.
- [x] Compare credits and the lyrics preview at both panel widths. Keep controls steady across line changes and allow translated artist roles to wrap.
- [x] Preserve reported roles for local tracks, including multiple main artists. Keep remote playback and tracks without roles on the existing fallback.
- [x] Show instrument, songwriting and production credits from Spotify’s session when available. Check linked and unlinked contributors, multiple roles, a track change and clearing the panel on sign-out.
- [x] Translate studio production credits in every bundled catalog. Keep distinct roles, omit duplicate labels and preserve unknown roles.
- [ ] Check the expanded credits panel on another account. Compare the same recording with Spotify Desktop and record any missing or mislabeled roles.

## Windows release roadmap

| Stage | Goal | Status |
| --- | --- | --- |
| 1 | Release graphics and redundant cached data on close to tray. | Fixed on the tested Direct3D 12 setup |
| 2 | Reduce foreground memory, CPU and GPU use. | In progress |
| 3 | Keep menus, resizing and animations responsive. | In progress |
| 4 | Simplify first sign-in and recovery. | In progress |
| 5 | Handle Spotify links from Discord and browsers, with reversible Windows integration. | In progress |
| 6 | Review all screens in Russian and English, in both themes and up to 4K. | In progress |
| 7 | Audit stability, licensing and release packaging. | In progress |
| 8 | Publish a tested installer, portable build and signed checksums. | [0.3.0 available](https://github.com/rstarway/Spotirust/releases/tag/v0.3.0) |

## Windows test coverage

The first stable Windows release is **0.2.0**. Open items below track further testing across accounts, devices and display configurations.

| Workstream | Evidence in development | What still needs a real-world check |
| --- | --- | --- |
| Catalog and profiles | The profile reuses the owner details from the public shelf, retries inconclusive startup reads and drops stale replies. The artist page has a ranked shelf and a full grid. | Repeat the signed-in comparison on a second account and compare the resulting cards on screen. The first account returned both badge states and a public shelf that grew from 84 to 147 playlists. |
| Desktop UI | Narrow and 4K fixtures cover both themes, Home paging, player menus and the artist banner edge. At 250% zoom, small windows can show the library or a playback panel across the full page. | Switch between Windows displays at 100%, 150% and 200%. Check frame pacing, memory and keyboard focus with the packaged build. |
| Account and playback | Tests exercise account resets, reconnects, cold launches, interrupted snapshot writes and sign-out while another player holds a playlist lock. | Repeat sign-in, library sync, playback, seek, sleep and sign-out on a disposable Windows profile. Repeat with another account. |
| Windows links | Local tests cover startup links and forwarding to a running instance. | Repeat in Discord, Edge and Chrome. Check consent, ordinary URLs and restoring the previous handler on removal. |
| Updates and release | The [published 0.2.0 update](https://github.com/rstarway/Spotirust/actions/runs/51637858726) passed on clean Windows runners from 0.1.0 Beta 2, Beta 2.1 and 0.2.0 Beta 1. Each installed player discovered the update, restarted and retained its settings. | Repeat the signed upgrade with two installed players and review the release assets, distribution and privacy items below. |

The [beta checklist](#windows-beta-checklist) tracks a subset of this work. Its checkboxes have different costs and overlap with the [end-to-end checks](#end-to-end-checks-before-tagging).

## Windows beta checklist

See the [desktop comparison](docs/desktop-parity.md) for the screen inventory, baseline and verification criteria. The checked items below are included in 0.2.0 Beta 1.

- [x] Stop automatic retries after catalog errors and reject late results on refreshed pages.
- [x] Wrap errors and keep Retry clickable on narrow pages. Localize playlist rate and quota messages while keeping access errors distinct.
- [x] Keep Queue and Recent visible beside Save and Close. Share layout between sidebar and fullscreen, and build the deduplicated playlist only when saving.
- [x] Keep submitted tracks attached to their playlist creation request if the dialog closes. Ignore duplicate responses and discard pending selections when accounts change.
- [x] Save long queues in batches of up to 100. Serialize edits to the same playlist, preserve selection on other pages and report confirmed progress after an interrupted save.
- [x] Check file locks before replacing the Windows client. Test unrelated processes, delayed exit, multiple copies and the no-close option.
- [x] Page Home shelves with arrows, retain horizontal gestures and adapt shortcut and card sizes to the available space.
- [x] Open Home shelves as grids with Back support. Keep the optional display name and the section label distinct for screen readers.
- [x] Add a collapsed Now Playing rail, distinguish the source from the album and separate link, save and artist actions.
- [x] Open matching saved songs from narrow and wide artist pages. Keep the search, sort order and playback list local to the selected artist.
- [x] Preserve known playlist saves and show how many public playlists a profile actually loaded.
- [x] Collapse playlist search when empty and unfocused. Add a local sort menu including artist, date, duration and a return to custom order.
- [x] Use supplied landscape art where its dimensions are known. Keep square artwork for the cover viewer. Hide incomplete running times.
- [x] Measure both playlist layouts at 1500 × 900 and 3840 × 2160 and check window cache and GPU release.
- [x] Open the track menu and cover from Now Playing. Keep the source link separate from the album and expose follow controls for listed artists.
- [x] Share one artist overview between the page and Now Playing. Keep song counts on a profile-only response and clear them on an explicit empty list.
- [x] Start the artist color wash below the photo and retain the playlist fade. Check both themes and scroll positions.
- [x] Page through artist releases and expand the full catalog without losing access to compilations and appearances.
- [x] Open lyrics and credits from Now Playing and show available label and rights information.
- [x] Pace startup reads and recover from a temporary rate limit without hiding available tracks and releases on an artist page.
- [x] Keep same-title releases with distinct Spotify IDs, share the artist overview during navigation and recover the first catalog page after a playback session reconnect.
- [x] Keep adjacent cards clickable when a Play overlay appears or leaves the viewport.
- [x] Compare popular releases and the fallback catalog on a signed-in account. Radiohead and Lana Del Rey each matched ten ranked entries and returned twenty distinct releases in date order.
- [x] Compare verified and unverified artists on a live account. [Check each track ID and overview](docs/testing.md#signed-in-catalog-check) in an isolated player before connection, after connection and after the sign-out state reset. Test a real account switch separately.
- [x] Limit wrapped preview lyrics to four lines. Retry an unavailable preview after reconnection, including when the panel was hidden.
- [x] Keep episode progress clear of the menu and show the actual save or remove action. Test both episode views with 5,000 entries.
- [x] Reset the search filter when selecting a browse category. Preserve pending library removals across concurrent reads.
- [x] Apply audiobook filtering to the podcast grid. Leave unresolved shows visible and eligible for a new check on the next shelf read.
- [ ] [Check the same layouts on mixed-DPI displays](docs/testing.md#packaged-window-measurements) and measure input latency, frame times and memory with the packaged build. Both monitors in the first visible and private runs reported 96 DPI.
- [x] Run isolated in-place upgrades with the released Beta 1, Beta 2 and Beta 2.1 executables. Verify unchanged files on a blocked attempt and a successful retry after unlocking.
- [x] [Rehearse a signed update locally](docs/testing.md#local-windows-update-rehearsal) with an ephemeral key and a test updater. Verify rejection of altered downloads, in-place replacement and the first frame of the relaunched 0.2.0-alpha.2 player. Separately verify the publisher signature of the installer and portable archive before handoff.
- [ ] Repeat with the publisher signature and two installed builds on a disposable account. Verify a normal tray exit, sign-in persistence and automatic restart.
- [x] Open your own profile from the avatar menu and find additional public playlists without losing the first page or search.
- [x] Verify real editorial banners and public playlist continuation. The [live catalog check](docs/testing.md#signed-in-catalog-check) found two separate desktop images and expanded Spotify’s profile from 84 to 147 unique public playlists.

## End-to-end checks before tagging

Repeat these checks on the release candidate.

1. Sign in with a second eligible account on a clean Windows profile. Confirm the library loads, restart and disconnect. Check that the next user cannot see the previous user's data.
2. Repeat the Discord playlist check from a cold start, then open a non-Spotify link. Verify the destination, one running player and unchanged playback. Repeat after restoring the browser and removing Spotirust.
3. Check keyboard navigation and readable text at high DPI on a real desktop. Include the sign-in card, library, search, player and Settings.
4. Test playback on a local audio device, including pause, seek and recovery after sleep. Do not transfer an existing remote session.
5. On a disposable account, save a queue with more than 100 distinct tracks. Check the first and last tracks, count and order after reopening. Repeat with the dialog dismissed, then compare the library count after restart.
6. Review the distribution and privacy items under [Release review](#release-review), then verify the approved build on a clean machine.

## Responsiveness and visual review

- [x] Verify repeated changes between the dynamic minimum, the Windows tracking limit and the original window size. Test a fixed 3840×2160 surface separately.
- [x] Instrument the first and repeat opening of the top-left menu in the [runtime probe](docs/testing.md#read-the-results). Count completed frames with a visible command row and exclude the gap between clicks.
- [x] Avoid drawing the page twice when the top-left menu measures its icons. Cover first and repeat opens with single-pass and multi-pass layouts.
- [x] Translate the application menu, keep focus when the memory reading changes and require a separate Enter to run a palette command.
- [x] Keep the selected command palette result through a library reorder. Cancel outdated clicks and discard editor history on close.
- [x] Keep Ignore link and Connect Spotify together inside the sign-in card at high zoom. Check all 17 languages in a 760 × 520 window.
- [x] Reveal incoming links in a scrolled sign-in card without discarding proxy edits. Ignore delayed dismissal of an older link, including a repeated URI.
- [x] Share a context menu across browsing cards. Verify keyboard activation, duplicate items, reordering and removal.
- [x] Reuse artist counts and discography rows across frames. Schedule date redraws at the next visible label change.
- [x] Compare [first and repeat menu opens](docs/performance.md#artist-navigation-and-menu-input) across renderers in fresh demo processes with empty and seeded artwork caches.
- [ ] Measure physical input-to-display latency on a visible desktop and repeat the comparison in an optimized build.
- [ ] Investigate the long intervals between menu frames on a private Windows desktop. At 1280×800 the instrumented Direct3D 12 demo reached 79 ms at p95 even with less than 1 ms of UI work at p95. Compare scheduling and presentation on a visible test desktop before changing frame pacing.
- [ ] Verify continuous resizing, display scale changes, interrupted animations and quick restores on a real desktop.
- [x] Keep the library toggle focused across both layouts and [match Now Playing entry to the recording](docs/desktop-motion.md#implementation-and-verification). Cover keyboard activation, lost pointer, interrupted slides and reduced motion.
- [x] Limit drag animation state to visible library rows and release it after settling. Test interrupted drags, idle scrolling and reduced motion.
- [x] Let automatic Now Playing yield when the window narrows. Keep panel choices across window recreation and reserve the actual width of the collapsed library.
- [x] Fit long labels in library rows and Home tiles while preserving full accessible names.
- [x] Keep search clear of window controls at high zoom. Test Browse, typing and Clear at the minimum field width and check header geometry in both themes and languages.
- [x] Size the centre column independently of the caption and navigation buttons. Check automatic Now Playing on either side of the width threshold and preserve saved panel widths.
- [x] Keep transport, seek, volume and panel controls separate at high zoom. Leave content space between the header and the remote player in a short window.
- [x] Use the active theme for the lyrics preview. Verify Russian card labels and pointer input for timed, untimed, invalid and stale lyrics using a paused fixture.
- [x] Limit artist, album and playlist headings to two lines. Keep the full title available on hover and through accessibility APIs. Check all three pages at five widths.
- [x] Share search results across frames. Reuse the original playlist page in both reply orders and prepare only four song rows for the All preview.
- [x] Fit long recent queries and translated Browse categories in narrow columns. Cover empty filters, episode-only results and artist links beside Play.
- [x] Synchronize the template and all 16 translation catalogs for Browse, Now Playing, library controls, lyrics and frame rate settings.
- [x] Check Settings in both themes and all 17 languages from 240 to 3840 logical points. Wrap the equalizer and preset controls and account for icons when positioning the theme buttons.
- [x] Skip the MilkDrop preset scan, controls and shortcuts when the plug-in is not built.
- [x] Translate link handling and command search in all 17 languages. Verify that changing language keeps a pasted playlist ID intact.
- [x] Keep the command palette and keyboard selection inside the window from 304×208 to 3840×2160 logical points. Check repeated arrow keys, backdrop dismissal, sign-out and Escape over full-screen lyrics.
- [x] Ignore blank image URLs and keep the square playlist cover in Home, Search, profile and library thumbnails. Retain the wide banner for the page header and fall back to show art for episodes without usable images.
- [x] Constrain filter overflow shading to the chip row. Compare narrow Search in light Russian and dark English at 1024×700 and verify loaded artwork after the initial frame.
- [x] Keep all Home filters visible and clickable in narrow windows across all 17 languages.
- [x] Check for signed Windows updates every 15 minutes while running. Keep installation on restart and respect the user's update preferences.
- [x] Keep short single words on one line when compact Home tiles have room. Check the German Liked Songs label at three widths.
- [x] Center the main column at 3840×2160, align Home shortcuts with eight shelf cards and keep Settings within a single group width. Compare six screens at 1024×700, 1920×1080 and 3840×2160. Exercise Search, Settings and Home at 100–250% app zoom.
- [ ] Verify the same layouts on 150% and 200% Windows displays, including dragging between monitors and scrolling an artist with a wide banner.
- [ ] Check Search and Settings on Windows at high display scaling. Verify keyboard focus and the equalizer's band order across a live resize.
- [ ] Check the player bar and Now Playing with native Windows scaling, long metadata, keyboard navigation and a screen reader. Verify the compact menu and the time tooltip at maximum zoom.
- [ ] Run the [panel and animation checks](docs/testing.md#panel-layout-and-animation) on Windows. Verify the narrow library, playback indicators and screen reader output in both languages.
- [ ] Review keyboard focus, light and dark colors, translated strings and the maximum zoom level at each supported window size.

## First sign-in

- [x] Check [packaged sign-in](docs/testing.md#packaged-first-run) on private Windows desktops. Exercise cold URI launch, restart, repeated HTTPS handoff and dismissal with playback stopped in Russian and English.
- [x] Start the login UI test with an empty app and default settings. Verify cancellation, manual entry and retry without storing an unconfirmed registration.
- [x] Keep browser declines, timeouts and provider errors visible on the login screen. Offer a retry with the same registration and a copy button for the local redirect address.
- [x] Fit the [sign-in card](docs/testing.md#sign-in-layout) at 50–250% zoom. Check the first action and manual field in all 17 languages at the smallest logical size. Respect reduced motion and power saving on the splash screen.
- [x] Allow a direct switch from the waiting Windows assistant to manual setup. Let Escape cancel the browser authorization wait.
- [x] Cancel the assistant with Escape and ignore late imports during manual entry or a retry. Test both orders of cancellation and completion.
- [x] Run the Windows form assistant against local fixtures in Chrome and Edge. Confirm asynchronous field updates without repeating writes, preserve existing values and leave agreement and submission to the user.
- [x] Test fresh Chrome and Edge profiles with default accessibility settings. Wait for the first document while the same window stays active, then follow that document only.
- [x] Offer an immediate retry after Save. Keep the retry read-only and prevent late results from starting a second sign-in.
- [x] Show the remaining Save window independently of tab detection. Keep repeated retries in read-only mode if the saved tab was missed.
- [x] Keep the retry button above the instructions at high zoom. Check both themes in all 17 languages up to 250% and at 4K.
- [x] Translate the Windows setup assistant, both timers and the manual fallback. Check that the helper remains available after Spotify rejects an unknown ID and never submits a manual import automatically.
- [x] Verify the packaged client on the live Spotify dashboard in Chrome with a fresh Spotirust profile. Confirm the name, description and redirect URI in the saved list before submission. The form used required-field labels and omitted the Web API selector.
- [ ] Repeat live form filling in Edge. Check cancellation and manual setup in both browsers.
- [x] Verify delayed Save recovery on the live Chrome dashboard. Retry recognized the saved app without a manual paste. After consent, the packaged client loaded Liked Songs and restored the same count in a new process without another prompt.
- [ ] Check automatic continuation when Save completes within the original 90-second wait. Verify a single authorization prompt without switching back to Spotirust.
- [x] Package the Windows installer and portable ZIP without the optional browser extension.

## Reversible Spotify integration on Windows

- [x] Test startup argument parsing, single-instance link delivery, delayed sign-in, tray restoration and stale episode replies in isolation.
- [x] Launch the debug and packaged Windows executables against an isolated receiver. Verify one navigation command per link, no command for an invalid link and a quiet hidden start.
- [x] Display the player Windows selected even when a Store app has no resolved executable path. Verify ownership separately from the display name.
- [x] Explain pending navigation on the sign-in screen without displaying the link. Allow dismissal without canceling authorization and keep the latest link across a retry.
- [x] Accept a single formatted chat link in search and Ctrl+K. [Check navigation order](docs/testing.md#link-navigation) and reuse a pending lookup when another launch repeats the same short link.
- [x] Cancel pending navigation on edits in Search and ignore late replies after cancellation or retry.
- [x] Keep multiple recognized links editable in Search and Ctrl+K instead of following the first link or searching the catalogue.
- [x] Check Chromium confirmation and cancellation with a temporary protocol in [isolated Chrome and Edge profiles](docs/testing.md#windows-and-browser-handoff).
- [x] Detect missing Default apps entries. Repair them on explicit registration and preserve the latest external handler for rollback.
- [x] Verify that the packaged router forwards an HTTP path and encoded query to the previous browser over loopback. Cover missing browsers, consent and unsupported subpages separately in tests.
- [ ] Verify desktop handoff from Discord, Edge and Chrome on Windows. Cover tracks, albums, artists, playlists, podcasts, episodes, Liked Songs and search. Confirm that shared URLs preserve case and links never start playback or change the output device.
- [x] Resolve short share links on explicit navigation, strip tracking parameters and ignore late answers after another request, navigation or sign-out. Verify one public Spotify redirect chain and HTML destination.
- [ ] Check browser prompts and more public short links, including direct `spoti.fi` redirects. Verify both accepting and declining the external app prompt.
- [x] Verify that the installed and extracted executables share a [single Windows receiver](docs/testing.md#installed-and-extracted-copies) and both deliver playlist links without playback commands.
- [x] [Review ZIP profile migration](docs/testing.md#zip-profile-decision). Keep the shared Windows profile in 0.2.0 and require explicit consent before any future import.
- [x] Offer link handling after sign-in. Explain what changes, let users decline and allow changes later in Settings. Keep startup independent.
- [x] Verify an HTTPS playlist from Discord in the foreground and from the tray on Windows with Store Spotify installed. See [Store app handoff](docs/testing.md#store-app-handoff).
- [ ] Test playlist links from Discord with Spotirust closed. Cover both `spotify:` and `https://open.spotify.com/playlist/…`. Open the page in a single instance without starting playback. Test both the normal browser path and the optional Spotirust Links router without an extension.
- [x] Show the active handler and explain how to finish setup if Windows or the browser needs confirmation.
- [x] Prompt before interactive removal when this copy handles HTTP or HTTPS. Test cancellation, returning to browser selection and explicit removal with simulated choices in the isolated installer.
- [x] Offer Discord routing on the final installer page after registration. Verify the opt-out path, recognize a second copy, and show active HTTP and HTTPS assignments separately.
- [x] Test restoration in isolation, including subsequent user changes and independent startup settings.
- [x] Exercise the staged Inno installer and uninstaller in a temporary directory and registry subtree. Cover a clean install, link registration, upgrades, opt-out, another copy, late transaction failure and external changes.
- [x] Remove startup entries created in Settings when uninstalling their executable. Keep independent startup choices on link restoration. Verify windowed and tray startup, typed backups and legacy upgrades with two copies.
- [ ] Test installation, upgrades, reinstallation and removal on fresh Windows profiles with Spotify Desktop, the Microsoft Store version and no Spotify client.

## Memory

- [x] Release filtered indices, positions and playback URIs with their source table. Cover eviction, hidden songs, page appends and offline recovery.
- [x] Reuse the filter buffer and skip per-frame scans of playlist dates and Liked Songs duration. See [large collection measurements](docs/performance.md#large-collections).

- [x] Budget texture sizes independently during fast scrolling and resizing. Verify handle release in egui and reuse full-resolution covers on larger surfaces. See [cover lifetime tests](docs/testing.md#cover-lifetime-during-navigation).
- [x] Reuse cached textures on page revisits. Track the account avatar, drag preview and Windows Media Player skin in the same budget.
- [x] Release abandoned playlist cover previews and retain shared JPEGs while a draft or pending upload still uses them.
- [x] Check [desktop artwork](docs/testing.md#desktop-artwork) off the UI thread. Release media-only payloads and keep a shared download when a row needs the same cover.
- [x] Defer retired artwork generation cleanup when a writer is renaming a file. Verify that closing and restoring the window can proceed.
- [ ] Measure foreground and tray memory with native media controls enabled on a test profile. Compare cold and cached covers, rapid track changes and paused playback.
- [x] Reuse two central scroll areas and keep positions for up to 60 distinct pages. Isolate loading views from saved positions across navigation and window recreation.
- [x] Keep tray limits on subsequent background sweeps. Release excess track storage and avoid sorting the entire cache on eviction.
- [x] Clear pending track reads, metadata, radio mixes and both history lists on account reset. Load local plays in the background only for the verified Spotify account.
- [x] Cover account changes, delayed reads, clearing one account and restoring another in the [local history tests](docs/testing.md#local-history-on-a-shared-pc). Leave unowned legacy history untouched.
- [x] Test deep scroll restoration after eviction, an offline retry and window recreation in egui. Check that a linked album track takes priority over a saved offset.
- [ ] Repeat the [navigation checks](docs/testing.md#navigation-and-cache-lifetime) with a live account and a native tray restore.
- [x] Release duplicate table rows when the main window closes. Test with 10,000 tracks and keep the original page data.
- [x] Exercise the native OpenGL renderer on a private Windows desktop at 760×520, 1280×800 and 3840×2160. Measure menu drawing, process and GPU memory, handles and idle CPU over repeated window destruction and restoration.
- [x] Bound retained cover palettes, colourless responses and failed reads. Keep the playing cover, reuse raw colours across theme changes and drop stale results after account reset.
- [x] Compare private and shareable resident pages, loaded image mappings, default heap statistics, live Rust bytes, window caches and GPU counters with empty and prefilled artwork caches.
- [x] Replay the renderer probe without a native window using the same instrumented executable and cached artwork.
- [x] Reproduce persistent private memory in an isolated Windows OpenGL context without the app. Compare hardware Direct3D 12 window teardown with OpenGL using the same artwork and window size.
- [x] Release the Direct3D 12 device on close, constrain per-window descriptor allocation and test the automatic OpenGL fallback across window recreation.
- [x] Compare fixed 4 MiB blocks with automatic allocation growth using the same instrumented executable and cached artwork. Record active, peak and settled usage separately.
- [x] Compare short and long pauses between restores on Windows. Track Rust allocations, heap commit, private resident pages and GPU memory with the default heap and Segment Heap.
- [x] Separate window initialization from background CPU samples. Count redraws during idle pauses and time the first UI pass after each restore.
- [x] Profile native window creation, adapter enumeration, device initialization and first UI pass on the reference Windows system.
- [x] Account for aligned texture storage and sampler index buffers on Direct3D 12. Verify eviction with 640 thumbnail uploads on hardware and retain visible artwork across idle pauses.
- [ ] Reduce adapter and device initialization time without keeping a graphics device alive in the tray. Recheck restore time and CPU cost on other Windows systems.
- [x] Check OpenGL context ownership across 18 window closures and compare normal and one-pixel artwork in [optimized Windows runs](docs/performance.md#window-lifetime-on-the-opengl-fallback).
- [ ] Reduce the higher background footprint reproduced on the OpenGL fallback.
- [ ] Compare idle and interactive memory on Intel and AMD drivers, hybrid laptops and Remote Desktop. Investigate active-window costs separately from the delayed release after graphics teardown.
- [ ] Compare the headless navigation probe with the packaged app on a real GPU. Record private bytes, working set, handles and GPU allocations before and after repeated tray cycles.

See the [Windows testing guide](docs/testing.md#graphics-and-memory) for the controls, workloads and counter definitions.

## Test stability

- [x] Isolate headless app profiles. Reproduced a saved track leaking into another test's initial session. A regression test covers isolation and cleanup. The late play-search test passed in full runs with 4, 12 and 24 threads and with `demo`. Tests for UI and authorization now use separate temporary profiles. A teardown regression checks that dropping a player closes the worker's command receiver even when a sender survives.

## Release review

- [x] Compare [both graphics paths in one executable](docs/performance.md#same-executable-different-renderer) with Spotifast on the same paused Home fixture. Record private memory by region type.
- [ ] Trace the 11.39 MiB difference in private regions between graphics paths. Separate decoded artwork and UI allocations from device and driver allocations. Check that improvements preserve the background working set.

- [x] Clear profile names, avatar references, local profile filters and retry state on sign-out. Reject late lookup results from the previous account.
- [x] Bind recent searches to the confirmed account. Test switching accounts, restoring settings, rejecting ownerless lists and canceling pending searches at sign-out.
- [x] Clear the resume point, recent contexts and local queue on sign-out. Verify the saved session and reject stale queue responses. Preserve the queue on same-account reconnect.
- [x] Test cold starts from disk with matching, different and missing account IDs. Delay playback and navigation restoration until profile confirmation. Preserve window geometry and prioritize new navigation.
- [x] Drop playlist drafts, notifications, pending lyric retries and old cover effects on sign-out or account switch. Verify that a failed local history clear is reported and can be retried.
- [x] Report delayed history cleanup failures across sign-out and account switches. Check a locked Windows history file and retry after unlocking it.
- [x] Filter web links and Spotify URIs in new log messages. Replace user and media identifiers with route templates in Web API diagnostics.
- [ ] Verify removal of retained local data on disconnect, including play history, cached lyrics, logs and old session files. Document the deletion schedule and test failure handling.

- [x] Verify the installer and ZIP payloads against the compiled executable, license and current notices before generating checksums. Check all three SHA-256 values for the local 0.1.0 build.
- [x] Verify the packaged Windows command name in help and version output. Preserve compatibility with the Cargo binary and updater.
- [x] Show the MIT license in About, open the packaged third-party notices on demand and provide inline account setup instructions.
- [x] Regenerate the Windows notices from the locked dependency tree and compare with the packaged text.
- [x] Compare the full license bundle in CI, before running Inno Setup and before packaged first-run tests. Include the project license, Inter, Noto Emoji and Lucide/Feather notices.
- [ ] Document the source and distribution permissions for the [README and runtime logo](packaging/windows/spotify_icon.png) and the [Windows icon](packaging/windows/spotifast.ico) used by Setup and shortcuts.
- [x] Trace the [three embedded skins](docs/assets.md#embedded-skins) to Spotifast 0.18.0 and compare the archives with upstream.
- [ ] Record the individual image sources and usage terms for the [demo screenshots](docs/screenshots), or replace the photos with original artwork before publishing.
- [ ] Before publishing source, review the rights to redistribute the included assets and review the project name and icon against [Spotify's design guidelines](https://developer.spotify.com/business/documentation/design).
- [ ] Resolve [Developer Policy § III.11](https://developer.spotify.com/policy) before distributing a replacement client. Record prior written permission or change the product scope and review again.
- [ ] For a shared registration open to all users, verify [Business access](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers) and approval of the integration. A Personal app covers its owner and up to five invited accounts.
- [ ] Publish a privacy policy and verify disconnection and data retention against [Developer Policy § I](https://developer.spotify.com/policy). Test two live accounts in the same Windows profile. [Account-specific local files](docs/windows.md#signing-out-on-a-shared-pc) persist after sign-out.
- [ ] Run the final stability review against the release candidate on clean Windows profiles. Publish the release and checksums only after approval.
