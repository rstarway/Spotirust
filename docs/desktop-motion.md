# Desktop interaction measurements

[Roadmap](desktop-parity.md) · 18 December 2026 · Windows, Russian interface

This is a design and test specification for the next update. Measurements describe one account and window configuration. They are not universal breakpoints. The source comparison uses [Beta 2.1](https://github.com/rstarway/Spotirust/tree/6b730db). Recheck the installed build before accepting changes.

## What moved

The reference recording contains 790 frames at nominal 60 fps, 2560 × 1440. Frame numbers start at zero. Track the dark dividers across the middle of the window, then track the artwork separately. An edge change and a content transition can occur at different times. The desktop overlays at either end of the clip are outside the comparison. Timing precision is about one frame. Input latency and the original easing function cannot be recovered from these frames.

| Frames | Observed geometry in physical pixels | Implementation consequence |
| --- | --- | --- |
| 212 → 213, 344 → 345, 398 → 399 | Home starts at x435 → 87 → 435 → 87. The library switches between 420 and 72 px in one sampled frame per toggle. The right edge stays fixed. | Keep the current 72 px rail. Switch column allocation once. Preserve the expanded width. |
| 213–238 | The thumbnail stays in the rail. The pointer leaves the library toggle, passes over Create and the toggle glyph changes. | Compare icon state and hover separately. A pointer crossing is insufficient evidence for a timed width tween. |
| 523 → 524 | The right divider jumps from x2125 to 2513. A narrow, dark 32 px target remains. The center gains 388 px. | Model a collapsed state separately from a disabled panel. A mirrored opening animation on close would miss the reference. |
| 558–574 | The inner edge of the right rail moves from about x2520 to x2508. A faint content preview appears. Width settles near 44 px after roughly 270 ms of visible motion. | Keep the reveal target reachable on hover and keyboard focus. Verify exit delay separately. |
| 613 → 614 | The right divider immediately returns to x2125. The panel content is still entering from the right. | Allocate the final column, clip the content and animate its horizontal offset. |
| 614–625 | The same artist image slides left to its final position in about 0.18–0.20 s. The previous scroll position survives. | Animate one subtree. Keep artwork size and the center grid stable during entry. |

### Replay target

Match a 66 × 35 patch of the artist banner at x2155, y183 in settled frame 638 against the same horizontal band. Subtract the final x coordinate. The following offsets are in pixels for a 420 px panel.

| Frame | 614 | 615 | 616 | 617 | 618 | 619 | 620 | 621 | 622 | 623 | 624 | 625 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Offset | 320 | 236 | 175 | 129 | 99 | 69 | 46 | 28 | 17 | 8 | 3 | 0 |

### Implementation and verification

The library switches between the saved width and 72 px in one layout pass. Hover or keyboard focus replaces the book glyph with a directional arrow. Both states share an accessibility node, so a second Enter restores the expanded width. Holding Enter toggles the rail once. Space still controls playback once per press, and typing in a focused search field retains normal key repeat.

The Now Playing rail reserves 32 px after an explicit close and grows to 44 px on hover or focus when space allows. It yields to the page on narrow windows. Losing the pointer clears the preview unless the rail has keyboard focus. Opening the panel allocates its final width immediately and slides a single clipped child containing the header and scroll area.

For elapsed time divided by 200 ms, let `t` range from 0 to 1. The fitted offset in `src/ui/now_playing.rs` is `width × (1 − t)² × (1 − 1.27t + 1.15t²)`. Width includes the two 16 px insets and excludes the shell gap. At the twelve sampled times above, the largest absolute difference for a 420 px panel fell from 21.98 px to 3.25 px. These values compare the formulas against recorded positions. Frame delivery still depends on the renderer and display.

The regression tests simulate 60, 120 and 144 Hz, change width during entry and verify that the animation stops requesting frames. Replacing the panel for a frame cancels a stale transition. Reduced motion and power saving skip the slide. A separate panel test requests two layout passes in the opening frame, checks that the column stays fixed and clicks inside and outside the moving cover. Check rapid reversals, retained scroll position, keyboard focus and monitor changes in a packaged build.

## Home shelves

At the reference size the center spans x435–2125. The first shortcut starts at x475. Eight shortcuts form four columns and two rows with 80 px art and 12 px gaps. The first recommendation row begins at y411. Eight covers fit fully, followed by part of a ninth. Cover size is 172 px with a 196 px pitch. The edge fades into the panel. The dark circular next button is about 32 px across, centered near (2093, 523), vertically aligned with the card including its caption. There is no horizontal scrollbar. The page retains its vertical scrollbar.

Beta 2.1 used 48 point shortcuts and a visible horizontal scrollbar. In the 0.2.0 source, `src/ui/home.rs::tile_height` uses 48, 64 or 80 points as available space crosses 1000 and 1320 points. At the widest setting, `CardLayout::WIDE` in `src/ui/widgets.rs` gives the artwork 172 points and the card 196 points. The shelf hides its scrollbar and pages with overlay arrows. The 230 ms scroll duration is an implementation choice pending measurement.

### Acceptance checks

1. Give each shelf stable state keyed by account, page and section identity. Use the same dimensions for loaded cards and placeholders. Allow captions to occupy two lines. Retain the partial next cover and fade only the overflowing edge.
2. Keep horizontal gestures and drag autoscroll. Hide the horizontal scrollbar. Give the overlay arrows their own focusable hit targets above cards. Never start playback from an arrow click. Expose a previous arrow only when there is content to the left. Focus must remain reachable without hover.
3. **Live check** — in a 918 px center column with five visible cards the first click advanced three pitches. The next click clamped to the last ~47 pixels. Previous moved three pitches back. Preserve the edge remainder. Keep Show all independent and retain a visible item when the library toggles.
4. **Remaining measurements** — [settled positions](desktop-followup.md) establish the stride at one width. Capture additional widths, timing, interruption and horizontal gestures before fixing the general rule or easing.
5. Check empty, one-card, exact-fit and one-pixel overflow rows, repeated section titles, long RU/EN captions, keyboard navigation, wheel propagation and Back. Offscreen covers should not all decode on a single click.

## Now Playing, top to bottom

The three stills show a 420 px right column starting at x2133, separated by an 8 px gap. The column has 16 px side insets. Content width is 388 px. At this window size the top bar ends at y63, the player starts at y1281 and a separate 24 px Connect strip starts at y1361. The bottom strip depends on playback state.

| Reference | Beta 2.1 source in `src/ui/now_playing.rs` | Acceptance test |
| --- | --- | --- |
| Fixed 64 px header. Context title, collapse, overflow and expand. Idle title moves to the inset when actions disappear. | Header outside scroll, album name or track title, album action and close. | Play the same item from an artist, playlist and album in isolated test sessions. Check the context label and destination after navigation, manual queue insertion and remote playback. Use an honest fallback for unknown context. |
| Rounded 388 px square at y127. Eligible songs have a video switch below. | Square artwork and album or show navigation. | Preserve aspect and destination. Reserve video space only for an available working action. |
| Large title, artist, share and save. | Ellipsized title, subtitle and save. | Fit both action targets at minimum width. Test multiple credited artists, long names, explicit labels and copy link feedback. |
| Tinted lyric preview at y662–839. Two strong lines and a faded continuation with a white expand action. | Tinted preview with up to four lines and guarded seek. | Preserve synchronized click-to-seek. The expand hit area must not seek. Check instrumental, unsynced, unavailable and stale responses. |
| Two landscape video recommendations before About. | No video row in the card sequence. | Verify availability and a working destination first. Collapse the entire section when absent. |
| About has a 388 × 259 banner, overlaid label, verified name, monthly audience, Follow and a short biography. | Artist link and follower total. | Use the correct metric. Never substitute followers for listeners. Check missing biography, portrait-only assets, unverified profiles and failed follow. |
| Credits show three contributors with roles, Follow and Show all. | First three artists and album metadata. | Preserve real roles and multiple roles per contributor. Do not infer composers from track artists. Check full credits and Back. |
| Tour dates show two rows with date, location and Show all. | No event row in this sequence. | Verify regions, time zones, past dates and available links. Omit unsupported data. |
| Next in queue ends the stack with a queue action and next track. | Existing next-item card. | Compare queue order, manual insert, empty queue, podcast and unavailable item. Opening Queue and returning should restore the correct panel. |

The scrolled reference places About at y144–589, Credits at 605–861, Tour at 877–1113 and Next at 1129–1265. The 16 px gaps and scroll position persist when moving from Artist to Home. Test this with identical playback before testing track changes. The latter still needs a reference. Keep card identity stable when metadata arrives late.

## Artist and library anchors

At 1690 px center width the wide artist banner is 558 px tall. The name precedes a pale verified badge and label, then a compact localized audience count. The same example uses 46.8 million in the hero and 46,773,588 in About. Derive both from a single available count. In Russian check decimal comma, grouping and plurals. The toolbar starts 24 px below the banner with a 56 px play button, preview art, shuffle, follow and overflow. Color fades into the list below.

Popular and the liked summary start at x459 and x1500 near y738. Compare five rows, active title, aligned stream counts, explicit and video markers, duration and expansion. The Music section starts near y1176 with popular releases, albums, singles and EPs, plus Show all. Retain access to additional discography categories. Test the narrow single-column fallback and missing data.

The library header pairs Create with expand. Filters sit above a separate search and sort line. Check hover-only collapse affordance, expanded navigation, current item versus playing item, pin, drag and restored scroll. Sample the glyph and list separately from the panel bounds.

## Keyboard paths to compare

[Spotify's Windows shortcut reference](https://support.spotify.com/us/article/keyboard-shortcuts/) provides test inputs. Confirm them against the installed desktop help overlay with both RU and EN layouts. The current dispatchers are `src/ui/keys.rs`, `src/ui/palette.rs` and `src/app.rs`. These are source comparisons, not live keystroke results.

| Reference input | Expected destination or effect | Spotirust check |
| --- | --- | --- |
| Ctrl+F, Ctrl+L, Ctrl+K | Local filter, search field, search overlay | Respectively opens Search, opens Liked Songs, opens the command palette. Resolve conflicts before remapping. Preserve existing commands through explicit alternatives. |
| Alt+Shift+L, Alt+Shift+R, Alt+Shift+J | Library toggle, right toggle, Now Playing navigation | Separate hiding the sidebar, collapsing it and focusing its content. Check Ctrl+B and the player's panel button. |
| Alt+J | Menu for the focused item | Check keyboard anchor, selection scope, nested menus, Escape and restored focus. |
| Alt+Shift+0 through 5 | Library and category shortcuts | Check each category with and without saved items. Record unavailable destinations individually. |
| Alt+Shift+H/S/M/N/C/Q | Home, liked tracks, personalized section, releases, charts, queue | Verify navigation history and whether Queue opens a page or side panel. |
| Ctrl+S, Ctrl+R, M, Space | Shuffle, repeat, mute, pause or resume | Spotirust binds bare S and R, M and Space. Test in a simulated player with text, dialog and list focus. |
| Ctrl+/, Ctrl+, | Help and preferences | Compare help entries against the active bindings. Test regional punctuation and modal focus. |

Use disposable data for any shortcut that changes the library or signs out. Avoid playback or device changes during layout capture. Compare context menus on the artwork, title, contributor, empty area and multi-selection independently.

## Order of work

1. Record the remaining interactions and establish identical zoom, panel widths and scroll positions. Save anonymized measurements only.
2. Build the Home shelf behind a per-surface style, then the right rail and reveal. Check geometry, input and idle redraws independently.
3. Resolve playback context and lay out the existing cards. Add optional cards only after the data and playback checks pass.
4. Align the artist and library details, then repeat the [release matrix](desktop-parity.md). Compare memory, frame times and request counts before and after each stage. A screenshot cannot certify interactions.

## Development progress after Beta 2.1

The following observations use the offline demo. Reproduce the wide artist layout with `--demo-page artist:art0 --demo-show artist-banner --demo-size 2316x1370 --demo-language ru`. Use `--demo-show light,artist-banner` for the light theme, `--demo-page liked-artist:art0` for the saved subset and `--demo-show profile-preview` for a partial public shelf.

* A 1690-point center panel places the artist title and Popular 24 points from the left. The second column starts at 1065. Below 900 points of usable content the liked card moves under Popular. The action tint starts at the bottom of the actual banner and fades over 170 points. The scroll test checks the mesh at two sizes and an offset of 220.
* The artist card matches a Spotify ID or, when missing, the credited artist URI. It includes collaborations and excludes artists who only share the name. The library may still be loading. Search and play operate on the matching rows currently available.
* Now Playing uses individual actions for linking, saving and following. A simulated pointer test checks 280 and 420 points with five credits. No playback command is sent by the test.
* Loading placeholders stop requesting animation frames offscreen, in the background, under reduced motion and in power saving mode.
* Horizontal shelves keep native horizontal input and use previous and next buttons on overflow. A 918-point viewport advances three card pitches. The last step clamps to the remaining distance. Regression tests exercise both themes, resizing and clicks over cards.
* Show all opens a grid for Made for you, Your top mixes, Recently played and Your top artists. These views share Home data. Recently played keeps up to 16 distinct songs on Home and shows all distinct songs with IDs from the loaded history on its own page. New releases retains its existing page.
* Wide personalized recommendations use the account display name when present. The generic title remains available for anonymous or fallback recommendations. Each Show all link has a distinct accessibility label.
* Home shortcuts now use 48, 64 or 80 points depending on available space. Wide artist pages allow a taller hero and a larger title.
* Explicitly closing Now Playing leaves a 32-point rail when there is room. Hover or keyboard focus reveals artwork up to 44 points. Reopening reserves the final width immediately and slides the content into the clipped panel over 200 ms. Reduced motion and low power skip the effect.
* The header resolves playback context separately from the cover destination. The artist card uses cached monthly listeners when available and labels followers separately. Demo captures covered light and dark windows and explicit collapse. The measurements above remain comparison targets for a live session.

### Offline runtime sample

Before the expanded Home grids, the [Windows development build](https://github.com/rstarway/Spotirust/tree/97b8f52) ran three navigation and tray cycles at 1280 × 800. The debug demo used a private desktop, Direct3D 12 and a GeForce RTX 4070 SUPER. All figures below are MiB. The settled phase was sampled after 20 seconds in the first and last cycles.

| Phase | Total working set | Private working set | Private bytes | Dedicated / shared GPU |
| --- | ---: | ---: | ---: | ---: |
| Window idle | 194.5–208.4 | 106.4–120.1 | 181.5–183.9 | 43.7 / 50.6 |
| Just hidden | 143.6–157.4 | 73.4–87.2 | 117.3–120.5 | 0 / 0 |
| Settled in tray | 92.8–93.0 | 22.6–22.8 | 35.6–35.7 | 0 / 0 |

No draws were recorded during each four-second idle interval. Scaled artwork and prepared row counters reached zero after hiding. Private bytes decreased across open-window samples while the working set increased. Three cycles cannot establish long-term memory behavior or compare a release build with another player.

Menu button release to UI output took 4.55–6.46 ms. The 95th percentile of intervals between menu frames was 75–78 ms on this desktop. UI output precedes display presentation. A visible desktop test is still needed for click-to-display latency.

After adding the grids, a separate 1280 × 800 Home probe used the instrumented debug build with cached artwork. It recorded zero idle draws over ten seconds. Private working set was 94.12 MiB on Home and 21.45 MiB after settling in the tray. Total working set was 180.64 and 90.25 MiB respectively. Dedicated and shared GPU counters fell from 35.66 and 42.57 MiB to zero. This single-screen workload differs from the navigation cycles above.
