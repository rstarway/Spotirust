# Desktop comparison inventory

Windows · Beta 2.1 baseline and current development · companion to the [parity roadmap](desktop-parity.md)

This is a test inventory, not a feature count. It covers the 19 destinations in [Page](../src/model.rs#L157), the eight variants of [Dialog](../src/model.rs#L1214) and additional ways into the UI. A route, action or translated string in source does not prove that the control ships, is reachable, or returns data.

**Demo** describes a route exercised with fixtures in the development build. **Observed** uses the supplied Desktop captures and comparisons in the roadmap. **Check** means the official interaction, Spotirust behavior or both need a matching run. **Conditional** means that access, content, OS or build affects visibility. An absent control in one capture is insufficient evidence of removal. This inventory does not establish coverage of undisclosed experiments.

## Destinations

Source names refer to [src/ui](../src/ui/) unless qualified. Each row describes a separate comparison. Use the same item, viewport and account on both sides. Check keyboard access and Back after each drill-down.

| ID | Route and source | Evidence and paired procedure |
| --- | --- | --- |
| D01 | Home · home.rs, widgets.rs | **Observed** wide tiles are taller, artwork larger, rows have an edge arrow instead of a visible horizontal thumb. Check hover, both ends, trackpad, focus, Show all, return offset, filter changes and resume after refresh. Compare narrow and wide layouts. |
| D02 | TopSongs · model.rs TopPeriod | **Check** enter from the account area. Switch short, medium and long periods. Compare audience visibility and empty history. Keep personal listening data off another user's profile. |
| D03 | NewReleases · new_releases.rs | **Check** compare the bell destination with the followed-artist feed. Inspect unread state, date grouping, album vs track navigation, partial failures and retry. |
| D04 | Search · search.rs, topbar.rs | **Check** empty browse, recent removal, paste, clear, rapid edits, result selection and filtered history. SearchFilter has All, Songs, Artists, Albums, Playlists, Podcasts and Episodes. No separate People filter there. Verify profile discovery independently of profile links. |
| D05 | LikedSongs · collection.rs | **Observed** Desktop showed avatar, total time and a mood/genre strip. Check filter overflow, sort, multi-select, remote save and removal, pending local change and reconnect. Count refresh latency separately from row refresh. |
| D06 | Albums · library.rs | **Check** saved albums, alternate editions, sort and view changes, pagination and unsave while in detail. Inspect list position on return. |
| D07 | Artists · library.rs | **Check** followed vs recently played, active indicator, follow changes, empty view and missing portrait. |
| D08 | Podcasts · library.rs, home.rs | **Check** compare Home discovery and followed shows separately. Open a recommendation and return. Test a new account without subscriptions. |
| D09 | Episodes · library.rs, show.rs | **Check** saved vs unfinished, resume marker, completion, missing audio and a removed show. |
| D10 | Playlist · collection.rs | **Observed** editorial landscape hero vs square layout. Check normal, personalized, collaborative, own, private, empty and unavailable lists. Compare owner link, saves, total time, sticky controls, sort, filter, hidden rows and duplicates. |
| D11 | Album · collection.rs, prerelease.rs | **Check** match the exact edition. Inspect multi-disc headers, credits, release date, copyright, unavailable tracks and other versions. Separately test countdown, pre-save, duplicate preview tracks and conversion to a released album. |
| D12 | Artist · artist.rs | **Observed** verification below name, short monthly count, five popular rows and a liked collection that can stack. Check narrow layout, expansion, nested discography filters, partial failure, related artists, bio, events and merchandise availability. |
| D13 | User · collection.rs | **Observed** avatar confirmed in Beta 2.1. Desktop shows social counts and separate shelves. Follow a playlist owner link. Compare own vs other profile, followers, following, privacy, filtering, pagination past 100 and unavailable accounts. |
| D14 | Show · show.rs | **Check** follow, filter, expand description, navigate publisher links and return from an episode. Check long descriptions and missing artwork. |
| D15 | Radio · model.rs Page::Radio, radio.rs | **Check** enter from a track, playlist, album and artist. Compare seed identity, saving, repeated items, unavailable stations and source restoration. |
| D16 | Queue · queue.rs | **Observed** Desktop retained Queue while showing lyrics in the center. Compare full page and panel, Queue and Recents tabs, current item, user-added vs context rows, reorder, clear, save as playlist and history refresh. |
| D17 | Settings · settings.rs | **Check** search a translated term, expand details, change theme and restore defaults. Compare search scope, section order, disabled reasons, restart hints and no results. Audit groups below separately. |
| D18 | HomeSection · home.rs | **Demo** open Show all from each supported shelf. Check position on Back, empty results, partial grids and focus at the right edge. |
| D19 | LikedByArtist · collection.rs | **Demo** select the liked card on a narrow or wide artist page. Filter, sort and return to Liked Songs. Verify local row order and playback targets. |

## Surfaces outside navigation

| ID | Entry and source | What to compare |
| --- | --- | --- |
| S01 | Shell · mod.rs, topbar.rs, app_menu.rs | Check first and repeated overflow open, dismissal, narrow header overflow, profile menu, updates badge, Back/Forward, double-click title bar, dragging beside search, resize edges and maximize across DPI changes. Compare custom vs system title bar. |
| S02 | Library · sidebar.rs, sidebar/ | **Observed** Desktop has a Create pill, expand control, search and sort below filters. Check icon hover, 72 px rail, hidden library, drag boundary, list/grid, compact mode, By you, pins, folders, nested collapse, reorder, autoscroll and restored width. |
| S03 | Panel arbitration · mod.rs, transition.rs | Spotirust chooses Queue, Lyrics, Friends, then Now Playing. Compare opening each from every other panel, closing, fullscreen and restoring the previous page. Check rapid reversal and reduced motion. |
| S04 | Now Playing · now_playing.rs | **Observed** fixed context header, collapse, overflow, expand, share, save and independent scroll. Spotirust derives the heading from album or title. Compare the same track from artist, album and playlist. Verify navigation and scroll survive a center-page change. |
| S05 | Context cards · now_playing.rs | **Observed** Desktop shows colored lyric preview, optional clips, artist biography and monthly listeners, role credits, tour dates and queue. Spotirust reads followers in the artist card and lists track artists and album in credits. Never substitute followers for listeners or infer composer roles. Verify each Show all and follow control. |
| S06 | Lyrics · lyrics.rs, now_playing.rs | Check unsynced, synced, missing, delayed and stale text. Inspect line seek, manual scroll, follow recovery, fullscreen, background contrast and return to Queue. Confirm a stale line cannot seek a new track. |
| S07 | Player · player_bar.rs | Compare art hover, title overflow, artist links, save, elapsed/remaining time, drag preview, mute restore, shuffle, repeat states, Connect strip and episode controls. Check disabled behavior with no current item. |
| S08 | Output · devices.rs, topbar.rs | Compare device popup, local restriction, active destination marker, refresh, disappeared receiver and local output selection. Use fixtures for transfers. Do not select household devices. |
| S09 | Friends · friends.rs | Check loading, empty, unavailable and populated states, relative times, current activity, context links, hover play and hidden activity. Verify privacy before displaying social data. |
| S10 | Context actions · widgets.rs, card_menu.rs | Compare right-click, overflow and keyboard menu on track, episode, album, artist, playlist and queue. Record visibility, order, enabled state and submenu depth. Refresh underneath an open menu to catch wrong-target actions. |
| S11 | Selection · widgets.rs, collection.rs, queue.rs | Check Shift range, Ctrl toggle, select all, copy/paste, drag before first and after last, duplicate occurrences, mixed unavailable rows, sorted or filtered reorder, Escape and focus after removal. Verify item identity after virtual scrolling. |
| S12 | Commands · palette.rs, keys.rs | Check command vs library matches, Cyrillic and Latin query, no results, Up/Down, Enter, Escape and previous focus. Compare command availability with top bar, settings and shortcut help. |
| S13 | Floating player · mini.rs, winamp/, skin_cards.rs | Check Ctrl+M, title menu and player entry, window restore and always-on-top behavior. Evaluate skin windows separately from the compact player. Never infer Desktop support from a Spotirust-only setting. |
| S14 | Sign-in · login.rs, login/, soloist.rs | Check fresh start, existing session, browser consent, cancel, expiry, retry, proxy errors, offline recovery, account switch, denied playback and a pending link. Inspect alternate setup only when actually offered. |
| S15 | Transient states · model.rs Toast and Action | Compare info and error toasts, slow response, unavailable playback, retry and stale result suppression. Check dismissal while switching pages. Current toast lifetime is 3.2 s. |
| S16 | Updates · update.rs, settings.rs | Check manual vs automatic, no update, newer prerelease, interrupted download, failed verification, tray-resident process and locked executable. Confirm installed version and settings after restart. |

## Dialog and shortcut coverage

Exercise each dialog by pointer and keyboard. Record default focus, Tab cycle, Enter, Escape, outside click, close during pending work and focus return. Use disposable playlists for mutations.

| Dialog in dialogs.rs | Additional cases |
| --- | --- |
| CoverArt | Small image to full resolution, failed replacement, resizing and dismissal |
| CreatePlaylist | Empty name, visibility, selected tracks and cancel |
| EditPlaylist | Description, unknown visibility, image draft, invalid image and failed upload |
| ConfirmDeletePlaylist | Owned vs followed list, cancel and failed removal |
| ConfirmPlaylistDuplicates | All vs some duplicates, insertion position and selected occurrence |
| Shortcuts | Compare displayed hints with actual bindings and keyboard layout |
| PremiumNeeded | Conditional eligibility, recovery and no playback side effects |
| PersonalAppIntro | Conditional legacy path. Verify whether reachable on this build before counting it as onboarding |

Windows bindings to probe from [keys.rs](../src/ui/keys.rs) and [the Windows guide](windows.md). These are Spotirust inputs. Record Desktop equivalents independently.

- Navigate with Ctrl+H, Ctrl+L, Ctrl+F, slash, Alt+Left/Right, Ctrl+Shift+A/B for current artist/album and Ctrl+comma. Check Page Up/Down and Home/End in nested scroll regions.
- Compare Ctrl+B with library collapse, Ctrl+Shift+Q with Q, L with F, Ctrl+M, Ctrl+K, Ctrl+slash and question mark. Verify Escape closes the topmost layer first.
- With a simulated player, test Space, Ctrl+Left/Right, Ctrl+Up/Down, Shift+Left/Right (10 seconds), M, S, R and B. Repeat while typing in search, inside dialogs and with a focused list. Verify no unintended playback, save or duplicate dispatch.
- Compare Ctrl+W, Ctrl+Q, window close, tray exit and a second launch. Confirm the process exits when explicitly requested.

## Settings and system boundaries

Check every group in [settings.rs](../src/ui/settings.rs) with and without a search filter. Record each visible control, current value, disabled reason, persistence after restart and reset behavior.

1. Account, browser setup, session recovery, Soloist, built-in playback and proxy. Verify sign-out isolates cached data.
2. Playback status, normalization, autoplay, gapless, cache, quality, output buffer, device name and restart. Include unavailable local files and missing folders.
3. Startup, tray, link ownership, title bar, theme pair, custom themes, art color, compact lists, middle-click scrolling, language, zoom, frame rate and visualizers.
4. Mini player, skins, equalizer presets, preamp, bands and storage. Distinguish clearing artwork, audio and play history.
5. Updates, release notes, source, keyboard help, licenses and third-party notices. Check missing files and offline behavior.

For [Cargo features](../Cargo.toml), use the Windows release configuration with **--no-default-features**. MilkDrop and soloist-native-audio are excluded. Check that unavailable controls and shortcuts stay hidden. Exclude demo probes and macOS-only menus from Windows parity.

Test [link parsing](../src/link.rs), [second launch](../src/single_instance.rs), [Windows associations](../src/windows_links.rs), [web routing](../src/web_router.rs) and [setup](../packaging/windows/spotirust.iss) as distinct stages. Compare URI, HTTPS, short share, Markdown paste, filtered search, referral parameters, malformed input and unrelated domains. Repeat from browser and Discord while closed, in tray, signed out and open. Record the OS prompt, handler, target, focus, duplicate windows and playback state. Verify decline, install, upgrade, competing handler change, uninstall and rollback in an isolated Windows profile.

## Conditional and secondary paths from Spotify Support

These are reference probes. Check the installed desktop version and region before classifying a difference. Follow the [motion and keyboard study](desktop-motion.md) for the corresponding panel and shortcut tests.

| ID | Reference path | Spotirust comparison |
| --- | --- | --- |
| H01 | [Advanced search](https://support.spotify.com/us/article/search/) | Compare individual and combined artist, album, track, year, genre and label tags, quotes and tag:new. Inspect query preservation through search, paste, Back and recent history. Separate unsupported parsing from empty results. |
| H02 | [Custom order](https://support.spotify.com/us/article/sort-and-filter/) | Select the playlist filter before testing custom order. Compare a local sort with a persisted reorder after reload and on a second client using a disposable library. |
| H03 | [Nested folders](https://support.spotify.com/us/article/playlist-folders/) | Compare drag, overflow menu, folder context menu and Create inside a folder. Include nested targets, duplicate names, invalid descendant moves and cancel. |
| H04 | [Listening activity](https://support.spotify.com/us/article/listening-activity/) and [private listening](https://support.spotify.com/us/article/private-listening/) | Compare viewing friends, sharing activity and temporarily hiding a session as separate capabilities. Hiding a panel must never imply a privacy change. |
| H05 | [Jam](https://support.spotify.com/us/article/jam/) | Check host and guest entry points and eligibility independently of Connect. Test invite, remote and shared queue states with fixtures. Do not send invitations or transfer playback during UI review. |
| H06 | [Now Playing](https://support.spotify.com/us/article/now-playing/) | Compare the save control for an unsaved item, a track only in a playlist, a liked track, and a saved episode. Check whether a second click opens a picker or removes a like. Verify with disposable data. |

## Closing the comparison

For each ID store both builds, OS, locale, DPI, zoom, pane widths, account eligibility, content type, entry path, steps, result, visual difference, accessibility behavior and evidence. Keep private captures outside the repository. Mark each interaction **match**, **difference**, **blocked**, **conditional** or **unverified**. Repeat hover-only controls, nested menus, disabled actions and shortcuts after resize and with keyboard focus. Split any newly discovered branch into its own test. Do not mark an entire screen matched from a single screenshot.
