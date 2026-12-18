# Accessibility and language audit

Windows Beta 2.1 · Source and catalog review · [Visual checks](parity-visual.md) · [Interaction inventory](desktop-inventory.md)

## Coverage

[Locale registration](../src/i18n.rs#L252) includes English and 16 translated locales. [Settings](../src/ui/settings.rs#L3265) enumerates all 17 plus System. The source still contains the language picker. Check whether users can find it through settings search, keyboard navigation and a short viewport.

Static checks on the bundled files gave these results.

- The [template](../assets/i18n/spotifast.pot) contains 943 distinct non-header context and message ID pairs. Each of the 16 PO files has all 943 with nonempty supplied translation forms and no fuzzy flag. Across these 15,088 pairs the sets of simple named placeholders matched the singular source key. This check cannot establish plural grammar, translation quality, required form counts or current extraction coverage.
- Each catalog has 48 entries containing the original project name in a translation. [The gettext wrapper](../src/i18n.rs#L5) replaces that name at runtime for plain lookups. Context and plural helpers are direct imports. Check actual rendered labels before reporting a branding defect. Preserve historical attribution.
- Scanning each Rust file under src/ui up to the first test configuration for direct Russian locale references and tag prefix checks found 35 occurrences across nine files. Login had 14 and Settings seven. Some branches still use catalogs. Treat these numbers as review leads.
- A scan of simple single-literal gettext calls with a dotted or identifier locale argument in that same scope found one missing context-free key, All. This excludes multiline comments, dynamic arguments, helper calls and code after the first test marker. Regenerate the template with the project's extractor before claiming complete coverage.

## Major findings

| ID | Evidence | Change and regression test |
| --- | --- | --- |
| A01 | [Login](../src/ui/login.rs#L461) supplies the waiting-for-browser help toggle only for English and Russian. The other 15 locales cannot open it from this control. [Link headings](../src/ui/login.rs#L349) fall back to a generic destination. | Translate the help toggle, redirect explanation and destination-specific headings through the shared catalog. Render a simulated waiting state with all 17 locales. Tab to help, expand, collapse, retry and cancel. Check short windows and long URLs without contacting an account. |
| A02 | [Home shortcuts](../src/ui/home.rs#L384) create Play on hover or during fade and disable it outside hover. [Shelf cards](../src/ui/widgets.rs#L2993) reveal Play on hover or current playback. The shelf card itself already scrolls into view and draws a focus ring. | Expose the secondary action to keyboard and assistive technology while the card or its child has focus. Keep the primary action as navigation. With pointer outside the shelf, Tab and Shift+Tab between items and actions. Verify a single intended action per activation with a mock backend. Test focus retention through fade and recycling. |
| A03 | [Now Playing artwork](../src/ui/now_playing.rs#L140) allocates a clickable region even when neither album nor show is available. The response has no explicit accessible name or focus ring. [Title and artist](../src/ui/now_playing.rs#L167) attach click handling to truncated labels. The entire artist subtitle targets only the first artist when that artist has an ID. | Give each valid destination a named link and a visible focus indicator. Omit the click target when no destination exists. Test album, episode, missing ID and multiple artists. Inspect AccessKit names, roles and actual destinations with Narrator. The current spoken output remains unverified. |
| A04 | [Search](../src/ui/search.rs#L26) and [command palette](../src/ui/palette.rs#L201) contain Russian or English strings outside the catalogs. For example, the pasted-link action falls back to English beside translated explanatory text. | Move labels, hints, empty states and command categories into catalogs. Rebuild the command list on locale change. Exercise single, multiple, malformed and expired links and no-match queries in French, Ukrainian, Japanese and both Portuguese variants. |

## Other findings and runtime checks

- **Minor, confirmed** — [Home](../src/ui/home.rs#L91) requests All without context. The template supplies [filter](../assets/i18n/spotifast.pot#L2590) and [selection](../assets/i18n/spotifast.pot#L3890) contexts. Use the filter context and remove the separate Russian override after checking the translation. A French Home fixture should show [Tout](../assets/i18n/fr.po#L2754).
- **Major risk, unverified** — [Palette close](../src/ui/palette.rs#L42) surrenders input focus without explicitly storing the opener. Verify actual egui focus recovery after Escape, outside click, repeated Ctrl+K and selecting a destination. Restore the opener on cancellation if the framework does not. When navigating, move focus into the new view.
- **Major risk, unverified** — [Font filtering](../src/theme.rs#L469) prunes fallback names including Arabic, Thai and Devanagari. Test mixed-script metadata independently of the selected UI language. Check joining, glyph coverage, truncation direction, combining marks, emoji sequences, CJK input composition, caret navigation and copy order. Measure font atlas use before adding global fallbacks.
- **Minor risk, unverified** — [Zoom buttons](../src/ui/settings.rs#L2255) display plus and minus. Check that Narrator distinguishes zoom from volume or playlist creation and announces the new percentage. Verify tooltips and focus rings at both limits.

## Layout and focus matrix

[Window minimum](../src/window.rs#L190) is 760 × 520 points. [Panel reservation](../src/ui/mod.rs#L148) combines a 500 pt page, optional 280 pt right panel and [library minimum](../src/ui/sidebar.rs#L725) of 0, 80 or 210 pt. Apply the 760 pt width floor. These are requested minima, not guaranteed monitor sizes.

| Library | No reserved right panel | Explicit right panel |
| --- | ---: | ---: |
| Hidden | 760 | 780 |
| Collapsed | 760 | 860 |
| Expanded | 760 | 990 |

1. Exercise one point below, at and above each threshold using constrained test viewports. Repeat with automatic Now Playing, explicit Queue, Lyrics and Friends, then full-screen lyrics. Confirm no panel oscillation, covered focus target or loss of saved width. Recalculate reservations when the proposed right rail lands.
2. Move between 100%, 125%, 150% and 200% Windows displays while the palette, language list or context menu is open. Combine with the [app zoom limits](../src/ui/settings.rs#L2255) of 50% and 250% and default zoom. Verify pointer hit regions, keyboard scrolling, popup bounds, text rasterization and recovery when the work area is smaller than the requested window.
3. From an editor, type Space, M, S, R and Q and use arrow keys with modifiers. Confirm the [shortcut guards](../src/ui/keys.rs#L35) preserve the text and caret. Repeat in IME composition, a modal and a selected track list. Capture emitted actions without playing audio.
4. Extend the [existing AccessKit tests](../src/ui/collection.rs#L4664) to cover these paths. Assert role, localized name, enabled state, focus owner and action count. Repeat in reduced motion, light, dark and high contrast. Record live screen-reader and mixed-DPI results separately from source checks.
