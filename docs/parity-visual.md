# Visual system comparison

[Roadmap](desktop-parity.md) · [Motion measurements](desktop-motion.md) · Windows Beta 2.1

## Capture conditions

The supplied Home and Artist PNGs decode to 2559 × 1439 pixels. The one-pixel difference from the nominal 2560 × 1440 recording matters for automated alignment. Register captures against the panel edges before comparing. Coordinates below are physical pixels, with the origin at the upper left. Source dimensions are logical egui points. Record system scale, app zoom and available center width before deriving responsive sizes. This is a source comparison against reference images. A live, same-size Spotirust capture is still required.

## Artist and Now Playing follow-up

The original tables below describe Beta 2.1. The following measurements come from a later Windows demo build. The reference shows Radiohead. The demo uses a different artist, sample metadata and a different photograph. These checks cover alignment and controls. Catalog coverage and the verification field still need a signed-in check.

| Measured feature | Spotify Desktop | Spotirust demo |
| --- | ---: | ---: |
| Top of both side panels | 63 px | 64 px |
| Width of each side panel | 420 px | 420 px |
| First bright row of the verification label | 543 px | 544 px |
| First bright row of the monthly audience | 576 px | 576 px |
| Cover in Now Playing | 388 × 388 px | 388 × 388 px |
| About photograph | 388 × 259 px | 388 × 259 px |
| Card inset on each side | 16 px | 16 px |

For reproducibility, follow the [artist demo steps](desktop-parity.md#checking-the-artist-page) with both saved panel widths at 428 points including gutters. Use a 2559 × 1386 working area and compare the upper left origins. The reference includes a taskbar below the working area. In the box from x488 through x657, count rows containing at least two pixels with every RGB channel above 208. Isolate the label and audience bands before measuring. A one-pixel difference is within rasterization tolerance.

The first row of the artist action area is y621 in both captures. At x1100 the dark demo shows RGB (10, 15, 18) at y619–620 and (18, 59, 72) at y621–622. The photograph has neutral shading behind white text. Its accent color starts below the photograph and fades into the page over 170 points. Check that the boundary follows the lower edge while scrolling in both themes. Playlist artwork retains its existing fade.

### Release shelf and credits

1. Open Music on a wide artist page. Page through the compact row, switch to Albums and Singles and EPs, then open Show all. Check that compilations and appearances are available in the full grid.
2. Repeat at a narrow width. Check keyboard navigation and the final card. Switch artists and verify that the previous row offset does not carry over.
3. Open the Now Playing menu and select Credits. Check the expanded card, available rights notices and artist links. Reopen the menu and check the lyrics action with a track that has lyrics.

### Remaining work in the right panel

1. Check an artist with a confirmed badge, a profile without one and a track whose artist becomes known after playback starts. Verify that no previous profile remains after an account switch.
2. Check the context heading, menu actions, lyric positions and About card with the same track and playback context on both clients. Check widths from 272 to 420 points. A wrapped listener count can change the card height.
3. Identify which contributor roles, tour dates and video actions are available from the active account. Keep unavailable actions hidden. Never infer composer credits or a verification status from artist order, registration or audience size.

## Shared measurements

| Role | Desktop observation | Baseline and change to test |
| --- | --- | --- |
| Shell | 8 px separators, 420 px side columns, 1690 px center, player 80 px plus conditional 24 px Connect strip | [theme.rs](../src/theme.rs#L259) and [player_bar.rs](../src/ui/player_bar.rs#L47) already use 8, 80 and 24. Preserve resize and conditional footer behavior. |
| Header | Top panels start at y63. Home spans approximately x1015–1063, then an 8 px gap and 474 px search field. | [topbar.rs](../src/ui/topbar.rs#L160) draws Home at 44 and [reserves 44](../src/ui/topbar.rs#L519) separately. Search caps at 440. Give layout and paint one shared Home diameter. Test 64 pt custom header instead of 56 in wide mode. Preserve the narrow stacked layout. |
| Gutters | Home starts 40 px inside the center panel, Artist text 24 px inside and side cards 16 px inside. | [mod.rs](../src/ui/mod.rs#L399) uses shared 24 pt page padding. [Now Playing](../src/ui/now_playing.rs#L42) adds 14 pt horizontal padding inside the panel. Assign padding by surface. Keep banners full bleed. |
| Home | 80 px shortcut art, 12 px gaps, 172 px shelf covers, 196 px pitch | [home.rs](../src/ui/home.rs) uses 48 and 8. [widgets.rs](../src/ui/widgets.rs#L19) gives the full card 172, artwork 148 and shelf pitch 179. Measure the painted cover and caption separately. Match skeleton geometry on every density change. |
| Artist | Banner spans y63–621. Order is name, verification and audience. | [artist.rs](../src/ui/artist.rs#L518) caps wide artwork at 292. The title ladder starts at 68 and a generic label sits above the name. Test width and viewport height together. Only render a verification badge with authoritative evidence. |
| Player details | Fixed 64 px header, 388 px artwork, 16 px card gaps. Controls appear on hover. | [now_playing.rs](../src/ui/now_playing.rs#L89) already separates header and scroll. Preserve the scroll anchor and expose hover controls on keyboard focus. |

## Color and optical checks

Samples from Home match the existing [dark palette](../src/theme.rs#L47). The shell at (100, 35) is #000000, panel at (22, 83) is #121212, search at (1200, 12) and artist card at (2280, 818) are #1F1F1F, and Connect at (650, 1368) is #1ED760. Retain these roles. The Artist wash at x450 changes from #490706 at y630 to #310D0C at y705 and #121212 at y803. Use this sequence to check the fade against the same artwork. Other covers need their own tint.

For the supplied Artist image, bound pixels where all three color channels exceed 208 inside each label. These are visible ink dimensions for those exact strings, independent of line height. Font size cannot be read directly from them.

| Label | Visible ink width × height | Top y |
| --- | ---: | ---: |
| Radiohead hero | 465 × 73 | 441 |
| Popular tracks heading in Russian | 205 × 22 | 739 |
| Creep in Now Playing | 63 × 23 | 588 |
| Radiohead in hovered panel header | 78 × 11 | 90 |
| Library heading in Russian | 116 × 13 | 92 |

Tune Inter weight, size and tracking by text role. Compare Cyrillic and Latin baselines before changing global font metrics. [Font setup](../src/theme.rs#L461) filters several fallback names including Arabic, Thai and Devanagari. Test mixed-script artist names even in English. Verify missing glyphs, shaping and right-to-left order separately before adding locales.

For Home, library, collapse, expand, shuffle, check, share and overflow icons, compare a contact sheet of default, hover, selected, focused and disabled states. Match outline weight, filled states and optical centering. Keep the hit rectangle stable while the glyph animates. Ensure selected playback and keyboard focus remain distinguishable.

## Delivery checks

1. Capture the shell at the same scale with centered search, update badge, long query and narrow window. Check caption dragging, focus bounds and desktop controls.
2. Apply surface spacing, text roles and icons before adding motion. At identical zoom target ±2 px on major edges and baselines. This is a proposed tolerance. Check final alignment manually with different font rasterizers.
3. Compare the [recorded panel trajectory](desktop-motion.md#replay-target) against [the existing opacity reveal](../src/ui/transition.rs). Keep the 72 px library rail. Test instant reduced motion, interrupted entry, pointer targeting and zero residual animation redraws.
4. Repeat with both side panels, either panel alone, and neither. Test 100%, 125%, 150% and 200% Windows scale, dark and light palettes, RU and EN, minimum size and 4K. Record clipped labels, image crop, focus loss and shifted click targets separately.
