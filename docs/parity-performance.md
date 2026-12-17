# Resource checks for the desktop redesign

[Interaction targets](desktop-motion.md) · [Test procedures](testing.md#graphics-and-memory)

This review uses the Beta 2.1 source. The risks below are implementation checks. No process or GPU measurements were taken during this review.

## First changes to review

1. **Home paging.** Keep one scroll offset and one target per live shelf. Drop removed sections on feed replacement and clear on account change. Store a stable item anchor across resize. Preserve the visibility check in [widgets.rs](../src/ui/widgets.rs#L2938), keyboard reveal and drag autoscroll in [shelf_cards](../src/ui/widgets.rs#L3090). Clip before requesting artwork. Avoid rendering a second row to animate a page turn. Test rapid reversal and final partial pages with a synthetic 100-item row. A stationary viewport must stop submitting artwork jobs once loaded.
2. **Larger images.** [Quick access](../src/ui/home.rs#L194) picks the image using the fixed tile height. Compute the responsive height once and pass it to both selection and layout. Reuse the existing size buckets and [texture options](../src/images.rs#L59). The same cover with different options can create two GPU textures. At equal scale, increasing a square from 148 to 172 pixels adds about 35% raw RGBA area before bucketing. At twice the pixel density the same logical square needs four times the base pixels. Profile actual allocations before changing limits.
3. **Right rail.** [Panel reveal](../src/ui/transition.rs#L34) currently uses a single opacity slot and respects focus budget and reduced motion. For the [measured slide](desktop-motion.md#replay-target), allocate the final column once, translate the clipped contents and their hit tests together, and stop repainting when settled. Avoid combining a new slide with the existing fade. A collapsed rail should retain a scroll anchor and reuse available art without fetching the hidden stack. Verify no stampede of variant requests while the edge widens.
4. **Context cards.** Bind lyrics and credits to the track, biography and events to the artist, and panel title to playback context. Reject stale replies independently when context changes without a track change. Fetch optional content on demand. Share concurrent reads between Artist and Now Playing. Do not copy full artist or playlist models into UI state. Test an artist change during loading, a missing result, a late reply after sign-out and a retryable failure.
5. **Motion and idle work.** Keep time-based interpolation and [power budgets](../src/power.rs#L29). Use one repaint source per active transition. Use a deadline for the next lyric line or timer. When paused, an unchanged title, a stationary pointer and a collapsed panel should produce no continuous animation ticks. Account for expected network wakeups separately. Keep texture creation and application callbacks outside egui context data locks.

## Retention boundaries

| Owner | Current behavior | Regression check |
| --- | --- | --- |
| [Artwork](../src/images.rs#L34) | 20 MiB accounting target for painted textures and waiting encoded bytes. 48 jobs, 16 slots reserved for visible work, six concurrent downloads. | Measure estimated texture bytes, decoded buffers and process memory separately. Visible artwork can exceed the target. Check for repeated eviction and upload of the same visible cover. |
| [Page caches](../src/app.rs#L11444) | Playlist, album, artist, show and radio targets of 12, 16, 10, 8 and 6. Compact mode targets two each. Track target falls from 800 to 128. | Exercise more pages than each target. Inspect retained entries after pending operations settle. Protect active context and unfinished edits. Count bytes as well as pages for large lists. |
| [Metadata](../src/app.rs#L8920) | 48 owners in foreground, six in background. Soft limit of 8,192 track keys with exceptions for one large result and protected owners. Artist headers expire here. | Attach artist additions to the same eviction path or explicitly budget them. Preserve shared track counts. Extend [the existing eviction test](../src/app.rs#L27367). |
| [Tray teardown](../src/app.rs#L1808) | Releases window textures, informs the art loader, clears table rows and applies compact budgets. | Deliver delayed replies after closing. Verify no new texture upload until attach, then restore the last panel position. Test minimize separately from actual teardown. |

## Comparison run before merging each stage

Use the [Windows procedure](testing.md#compare-two-home-builds) with `--no-default-features`. Match build profile, renderer, DPI, account fixtures and artwork on both revisions. Use a simulated paused session and no output transfers.

- Record a cold launch and a warm baseline separately. Run Home paging, panel toggles, Artist → Playlist → Back and resize ten times. Sample a quiet minute before and after the loop. Repeat three times.
- Capture frame-time median and p95, longest stall, idle CPU, repaint causes, private bytes, working set, GPU allocations, live textures and repeated requests. Use the instrumented build for attribution only.
- Close to tray, allow delayed cleanup, then restore. Repeat with reduced motion and a high-DPI window. Compare like-for-like runs. Investigate sustained growth across warmed cycles, new idle frame loops or repeatable timing regressions before release. A lower working set alone cannot establish that allocations were freed.
