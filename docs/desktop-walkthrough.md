# Windows desktop walkthrough

18 December 2026 · [Roadmap](desktop-parity.md) · [Test inventory](desktop-inventory.md)

Spotify Desktop (Store package 1.309.2055.0) and Spotirust 0.1.0-beta.2.1, Russian interface, same machine and account. Evidence comes from live window views, accessibility labels and source inspection. The controls below were inspected without starting playback, changing output, saving content, accepting invitations or changing account settings. A menu entry establishes visibility only. Availability can vary by content and account.

## Paired observations

| Scenario | Spotify Desktop | Spotirust | First change |
| --- | --- | --- | --- |
| D01 Home, maximized at 2560 × 1392 | Collapsed left rail and expanded right panel. Center starts at x87, first tile at x169. 80 px tile, 172 px shelf artwork. | Expanded library and closed right panel. Center starts at x364, first tile at x745. 48 px tile, 148 px artwork. Opening at 1167 × 847 also produced 48 px tiles. | The 381 px leading space on the wide Spotirust page reflects the centered 1425 pt cap. Give Home a responsive width and a separate shelf viewport. Compare again with matched panel widths before setting breakpoints. |
| D01 Podcasts without subscriptions | Recommended episodes and a second filter for followed shows. | Search and Episodes above an empty subscription grid. | Separate discovery from subscriptions. Keep search available even if the feed fails. Check the saved-show grid against the audiobook exclusion in the sidebar. |
| D10 Same editorial playlist after loading | 109 tracks, 1,909,743 saves and 4 h 57 min. Owner byline links to Spotify. | Same count, description and linked owner. No saves or time in the settled header. | Trace the loaded revision, display eligibility and metadata merge. Verify totals against a complete snapshot. These numbers are one observation only. |
| D10 Ctrl+F on that playlist | Opens the playlist filter. | Navigates to Browse and focuses the global field. | Give the current collection first refusal. Preserve global search via Ctrl+L, update Liked Songs binding and help together. Test Escape, Back, text entry and keyboard layouts. |
| D17 Settings | Search, language, playback, display, video and Canvas, effects, output, startup, storage, proxy and compatibility. | Search, Soloist, account, app, appearance, locale, zoom, proxy, mini player, storage, sign-in and updates. | Group common controls by task, retain client-specific settings and search synonyms. Test access from the profile menu. Avoid treating settings labels as evidence of playback support. |

### Two menus for the same followed playlist

The playlist overflow in Spotirust showed Play, Shuffle and play, Remove from library, Playlist radio, Copy link, Open in Spotify and Refresh. The reference offered removal, queue, Jam, Mix, profile inclusion, reporting, taste exclusion, move, add to another playlist and share. Check owned, collaborative and unfollowed cases before sharing a menu model. Keep useful existing commands. Show service actions only with working destinations and accurate current state.

The official sort popover offered custom order, title, artist, album, date added, release date and duration, alongside compact and list views. [SortColumn](../src/model.rs#L1066) lacks separate artist and release-date keys. Implement stable sorting with unknown dates last and preserve the original playback index of duplicate tracks. Sorting the view must not reorder a remote playlist.

## Official client observations with source comparisons

| Entry | Live reference | Implementation boundary |
| --- | --- | --- |
| S02 Create on the collapsed rail | Playlist, mixed playlist beta, Blend, folder and Jam. | [Sidebar](../src/ui/sidebar.rs#L876) opens ordinary playlist creation. Displaying Blend attribution or expanding folders does not implement creation. Verify folder writes separately. |
| D01 Audiobooks | Recommendations include a separate eligibility label. | [Home filters](../src/ui/home.rs#L98) expose All, Music and Podcasts. Saved-show classification alone cannot supply discovery or entitlements. |
| D03 Bell | New items with Music and Podcasts & shows filters. | [New releases](../src/ui/new_releases.rs#L18) focuses on followed artists. Add episode data, dates and partial failures before combining feeds. |
| D04 Browse → Events | This weekend and next weekend, location prompt and event listings. No location entered. | Test no-location, manual city and unavailable-region states with fixtures. Verify the event source before adding an artist tour card. |
| S01 Profile → Recent | Music filter and date-grouped grids. The profile menu also offered account, profile, help, settings and sign out. | Compare with Home recents and Queue history. Keep separate destinations if their item types or ordering differ. |
| Track overflow inside D10 | Playlist add, like, queue, hide here, taste exclusion, Jam, sleep timer, radio, artist, album, credits and share. | Compare [row actions](../src/ui/widgets.rs#L1099) by context. Hiding locally, removing an item and changing recommendations have distinct consequences. Verify timer behavior with simulated playback. |
| S04 Now Playing | On another paused song the visible stack contained Credits and Next without the full set of cards in the artist references. | Render optional sections independently and collapse empty gaps. Recheck a matching context and scroll position in both clients. |

### Shortcuts that are easy to miss

The live Ctrl+/ overlay lists Ctrl+Alt+F for library search, Ctrl+Shift+N for folders, Shift+comma or period for speed, Shift+C for captions and Alt+Shift with arrows to resize either panel. It also lists Alt+Shift+6 and 7 for authors and events. Those last two attempts did not produce confirmed dedicated destinations. Events was reachable through Browse. Check input language, library eligibility and focus before declaring a binding broken. Ctrl+F was exercised in both applications. See [keyboard comparisons](desktop-motion.md#keyboard-paths-to-compare).

## Resource snapshot

After navigation, the paused Spotirust window had been restored to its smaller size. Spotify remained maximized behind it. Process parent IDs confirmed two Soloist descendants. Values are one sample in MiB, rounded per group.

| Processes | Working set sum | Private bytes sum |
| --- | ---: | ---: |
| Spotirust (1) | 175.7 | 171.3 |
| Soloist (2) | 85.4 | 45.5 |
| Combined | 261.1 | 216.8 |
| Spotify (7) | 1338.2 | 1215.9 |

The windows had different visibility, panel sizes and histories. Shared pages can be counted more than once. Private bytes measure committed private memory. This sample establishes neither a leak nor a controlled performance advantage. Run the [repeated comparison](parity-performance.md) before publishing performance claims.

## Delivery order

1. **Home and shell** — remove the wide-screen constraint for Home only, match tile density and implement arrow paging. Test the final partial row, keyboard, Back and no unintended playback. Use the [measured stride](desktop-followup.md) and record motion timing before tuning easing.
2. **Panel and collection behavior** — implement the measured right rail, contextual title and retained scroll. Route Ctrl+F locally and fix the playlist metadata path. Verify one playlist across two layouts.
3. **Content coverage** — prioritize podcast discovery, release filters and profile pagination. Gate optional features using [data availability](parity-data.md). Recheck [visual targets](parity-visual.md) after each change.
4. **Open evidence** — match the same pane widths and zoom, inspect remaining nested menus and owner-only flows, validate media and account-changing actions with disposable fixtures, and run accessibility, 4K and resource checks. The [full inventory](desktop-inventory.md) remains the checklist. This walkthrough does not certify every route.
