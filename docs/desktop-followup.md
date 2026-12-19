# Desktop audit follow-up

18 December 2026 · Windows · Spotirust 0.1.0-beta.2.1 and Spotify Desktop 1.309.2055.0

This pass combines direct observations with isolated failure tests. The [inventory](desktop-inventory.md) identifies routes. No playback, device transfer, account edit or playlist mutation was requested. UI comparisons used Russian. Measurements apply to the observed layouts.

## Development status, December 19

The seven cases below now run in the library test suite. An eighth case rejects late release data after sign-out. The tests also exercise explicit retry, stale podcast errors at matching offsets, a wrong offset in the current request and independent search categories. Run `cargo test --locked --no-default-features --lib audit_` on the current source. Use the patch only with the historical revision below.

## Release blockers and test evidence

Run the [test-only patch](catalog-regressions.patch) in a disposable copy of the [audited source](https://github.com/rstarway/Spotirust/tree/a575c74) with this patch file copied into docs. The patch adds seven assertions inside the existing app test module. It changes no production code. All seven should fail on the baseline and pass after repairs. Keep them as normal tests when implementing fixes.

```powershell
git apply --check docs/catalog-regressions.patch
git apply docs/catalog-regressions.patch
cargo test --locked --no-default-features --lib audit_
```

The existing suite ran separately with 2,094 passing, 7 ignored and no failures. The new tests inject responses and render egui frames where relevant. They measure scheduling and state transitions. They cannot establish how many HTTP requests reached a server or which sound was output.

| Priority | Test suffix after audit_ | Observed failure | Required invariant |
| --- | --- | --- | --- |
| P0 | failed_feed_should_stay_failed | Four simulated rate limits advanced the release generation from 1 to 5. | Remain failed until a deliberate retry or controlled recovery. |
| P0 | failed_tracks_should_stay_failed | One frame after a track error advanced the request generation from 1 to 2. | Keep the error visible. Rendering cannot initiate a retry after failure. |
| P0 | failed_album_footer_should_wait_for_retry | The failed album grid emitted LoadMore immediately on drawing. | Gate automatic loading independently from the manual retry path. |
| P0 | refresh_should_replace_rows | With an intermediate frame between request and response, the row cache returned URI A after B succeeded. | Derive the table and every play action from the same accepted revision. Play was not clicked. |
| P1 | playlist_failure_should_allow_track_paging | The next offset for tracks remained 10. The shared search guard returned None after a playlist failure. | An error in one result category must leave other continuations usable. |
| P1 | show_refresh_should_reject_older_continuation | After a new first page, an obsolete continuation grew the list from one item to two. | Accept only the expected offset within the active generation, including error paths. |
| P1 | repeated_cursor_should_stop | Three identical synthetic replies produced three copies of one artist. | Stop a non-advancing cursor and avoid duplicate rows. Real occurrence of this server response remains unknown. |

See [catalog code paths](parity-catalog.md) for line-level evidence. Fix the two release stages together, then separate accepted data revisions from request generations. Extend tests with offline recovery, manual retry, stale errors and account switches. Recheck the existing successful refresh and cancellation cases.

## Live findings

### D12 · Discography

On Radiohead → Albums the installed client displayed ten cards, ending with a 2001 release. One Load more click returned the localized temporary limit message with Retry. Earlier cards and related artists survived. The 2017 reissue was visible but the 1997 original could not be reached through that continuation. No repeated requests were made manually.

[The preview handler](../src/app.rs#L10747) retains a zero catalog offset because the sources have different orderings. [Load more](../src/app.rs#L14845) sets full_catalog when items already exist. [Session routing](../src/backend.rs#L6731) only selects the overview for non-full requests. [The remaining catalog path](../src/backend.rs#L6290) is therefore still subject to availability limits. The displayed message alone does not distinguish an exhausted quota from a temporary rate limit.

Keep the preview on screen, label it as partial and preserve the current filter and scroll. Offer search by artist and album as a separate user action where available. Respect retry windows, coalesce requests and avoid offering repeated automatic retries. Check for an authorized paginated catalog before promising complete coverage. Never substitute a later edition based on title alone.

### D01 · Carousel and density

At 1442 × 867 with the library collapsed and the right panel open, the Spotify center was about 918 px wide. Four shortcut columns still fit with 48 px art. The personalized shelf had five whole covers at x128, 306, 483, 661 and 839. The right button was near (974, 676). The arrow and hover Play target were very close. Verify exclusive input ownership.

| Step | Horizontal displacement from start | Other observations |
| --- | ---: | --- |
| Start | 0 px | First card fully visible. |
| Next | ~533 px | Three card pitches. The fourth item took the first position. |
| Next | ~580 px | Only ~47 more pixels. The right arrow disappeared. |
| Previous | ~47 px | The same three-pitch movement in reverse, with the first item partially clipped. |

The neighboring shelf and main scroll stayed fixed. This rules out a full five-card stride at this width. Sample additional widths before extrapolating. The captures establish settled positions only. Keep the 172 px wide-screen art target separate from the ~154 px covers here. The artist releases grid at the same width instead used four ~201 px covers.

### Other paired and reference checks

- **D05 Liked Songs.** Both clients reached 103 tracks and 5 h 25 min. Spotirust showed the count before the duration appeared. A Spotify mood chip changed totals to 43 and 2 h 37 min. Clearing restored both. Spotirust text filtering left one matching row with the original index and collection totals, and Back from the album retained the query. A text filter and a mood subset have different semantics. Do not equate them automatically.
- **D11 Album.** Spotify showed the original OK Computer, 12 tracks and 53 min 41 s, publication date, copyright and phonographic copyright. Its Share submenu offered album link and embed code. In Spotirust, Kid A opened from a filtered track row, loaded 11 tracks and 47 min 11 s, a full date and rights notice. These were different albums. A same-edition comparison remains open.
- **D12 Artist.** The same audience number appeared in both clients. Spotify shortened it in the hero and retained the precise count for accessibility. Spotirust used English comma grouping in Russian. At narrow width it showed a generic artist label. Check [the hero](../src/ui/artist.rs#L494), localized grouping, verified state and stacked liked summary together.
- **D15 Radio.** Both artist menus opened a 50-track station without starting playback. Durations differed. Dynamic selections need not be identical. Spotirust classified the artist as a track in the Russian title. [The shared name formatter](../src/app/radio.rs#L36) passes every seed through [a track-specific translation](../assets/i18n/ru.po#L1338). Use a neutral station title or typed labels. Test song, artist, album and playlist seeds.
- **S02 Library.** Spotify exposes recency, addition date, alphabetical and creator sorting. Custom order appeared after filtering Playlists. The same filter exposed personal and Spotify subcategories. Artists changed the search scope. Four view choices appeared across compact and standard list and grid modes. Verify every combination with a persisted sort and keyboard focus.
- **D02 and D13 Profile.** The official profile exposed separate follower and following links, a private monthly top-artists section, recent items, profile editing and copying a profile link. Keep private rankings separate from public discovery. Spotirust top tracks are a different destination.
- **D14 Show.** A Spotify recommendation opened a show with a rating count, local search, order selector and filters for all, unplayed and in-progress episodes. Episode rows exposed save, download, copy and overflow. No follow, download or save was performed. The episode overflow contents remain unconfirmed.
- **D16, S03–06.** The official queue and recent tabs switched and closing restored Now Playing. In Spotirust Q opened Queue, L replaced it with unavailable lyrics and closing returned to the center page. For the same paused track, the reference credits included composers. Spotirust listed artist and album. The Spotirust right panel retained independent scroll through Home → Artist → Home, which should be preserved.

## Resource observations

The installed process stayed paused. Each pass followed Home → Liked Songs → Settings → Home at restored size. The figures below exclude Soloist. They measure only the Spotirust process.

| Pass | Working set MiB | Private MiB | Handles |
| --- | ---: | ---: | ---: |
| Before | 176.0 | 172.1 | 948 |
| 1 | 181.2 | 177.2 | 969 |
| 2 | 180.6 | 176.9 | 972 |
| 3 | 178.4 | 174.7 | 953 |
| 4 | 180.3 | 176.7 | 948 |
| 5 | 177.0 | 173.1 | 948 |

There was no monotonic growth in these samples. The endpoint was 1 MiB above the start in both measures. This short run cannot exclude delayed leaks.

### Offline navigation stress test

The existing [offline probe](../src/demo.rs#L2698) completed 1,000 cycles in 180.23 seconds. Each cycle exercised ten rounds across five pages with three frames per page, then detached the waker, called window_gone and recreated the context. That is 50,000 page visits and 150,000 frames. Assertions checked zero retained table-row bytes at teardown and unchanged simulated playback. Values below are process working set samples from [process_ram_mb](../src/theme.rs#L505).

| State | Median cycles 1–100 | Median 401–500 | Median 901–1000 | Highest sampled MiB |
| --- | ---: | ---: | ---: | ---: |
| Active | 71.24 | 72.69 | 72.76 | 73.80 |
| After teardown | 67.22 | 68.69 | 68.81 | 70.56 |

Most of the increase happened early. The last five 100-cycle active medians ranged from 72.63 to 73.08 MiB. This debug harness excludes native presentation, actual tray behavior, GPU allocations and child processes. Compare the same harness across revisions. Use [the native procedure](parity-performance.md) separately.

## Remaining checks

Prioritize [upgrade and browser rollback](parity-windows.md) in a disposable Windows environment. Check [accessibility and language gaps](parity-accessibility.md) on real layouts. The device chooser, actual playback, account changes, external saves, owner-only actions, 4K mixed DPI and uncommon service responses still require separate evidence.

## Development disk usage

A local audit found about 179 GiB of debug artifacts in the primary build directory and roughly 51 GiB across auxiliary target directories. This is a development machine observation. The largest contributors were incremental state, object files, library archives and Windows debugging symbols. File-size sums can count hard links multiple times. Record unique file identities before estimating reclaimed space.

- Keep a shared Cargo target per compatible toolchain, target and build profile for short-lived test copies. Avoid simultaneous writers during benchmarks. Use a short-lived target with incremental compilation disabled for disposable builds when the shared cache is unsuitable.
- For local disk-constrained test runs, evaluate Cargo profile overrides for reduced debug information and disabled incremental builds. Compare build time and crash diagnostics before changing repository defaults.
- [Test application](../src/app.rs#L27445) and [accessibility fixtures](../src/demo.rs#L2127) include process IDs in temporary paths. Reusing the same name within one process does not remove older runs. Use owned temporary profiles with cleanup after writers close, as in [headless_app](../src/app.rs#L31721). Test success, panic and interrupted cleanup independently.
- Inventory generated paths first. Keep source checkouts, uncommitted changes, signing material, user profiles, distribution bundles and unique evidence separate from disposable compiler output. Never delete an entire workspace or all temporary paths matching a product prefix.
