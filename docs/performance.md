# Windows memory use

## Listening history in development

The Recent tab shares a track's metadata with its source entry. The play time and context still belong to each listen. Home and the queue reuse the same track when preparing a menu or a visible row. On Windows x64, the inline history entry shrank from 664 to 80 bytes. The separately allocated track still takes memory.

A Windows release probe compared the code at `e2a7cf4` with the shared version. It kept the inputs alive during the merge. Up to 500 records came from the local list and the remainder from a synthetic remote list. Each had a distinct track ID, timestamp, artist, album and three cover URLs. The merged JSON was byte-identical across implementations at all three sizes. Each cell shows the median of six fresh processes per version after one warm-up pair, alternating the order.

| Plays | Before merge, MiB | With merged view, MiB | Merge, ms | Prepare 20 playable items 1,000 times, ms |
| ---: | ---: | ---: | ---: | ---: |
| 500 | 5.99 → 6.06 | 7.33 → 6.27 | 0.535 → 0.120 | 7.240 → 0.157 |
| 2,000 | 9.16 → 9.34 | 14.37 → 9.93 | 1.549 → 0.268 | 6.591 → 0.157 |
| 10,000 | 24.97 → 25.51 | 40.73 → 27.96 | 9.491 → 1.024 | 6.500 → 0.157 |

The extra allocation for each track slightly increased the working set of the input alone. Sharing saved memory once the combined view existed. The row test only constructs and drops playable items. These numbers exclude the rest of the player, graphics, network requests and actual playback. The large cases test scaling and do not imply that Spotify returns that much history.

## Liked Songs tables in 0.2.0-alpha.8

Playlist pages, table rows and the queue now share track and episode metadata. A row gets its own copy when a local-file flag or availability changes. Old playlist and Liked Songs files retain their JSON shape. The in-memory table row on Windows x64 shrank from 640 to 64 bytes, excluding the metadata it points to. The unfiltered table now reserves space for the actual number of rows.

A standalone Windows release probe compared alpha.7 and alpha.8 with the same synthetic library. Each row has a distinct ID, a title in English and Russian, an artist, an album, three image URLs and a timestamp. Each process holds a server list, a view and a pending disk snapshot. It opens the table, sorts by lowercase title, filters on a substring, then removes one item and builds another table while the first is still held. Retaining both tables models the overlap during replacement. The probe checks the row after the removed song. Each value is the median of six processes after one warm-up pair, alternating the order of the builds.

| Songs | Working set with table, MiB | During replacement, MiB | Build rows, ms | Rebuild rows, ms | Title sort, ms | Filter, ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 9.27 → 7.64 | 10.79 → 7.75 | 0.93 → 0.06 | 0.73 → 0.03 | 0.18 → 0.18 | 0.17 → 0.18 |
| 10,000 | 43.70 → 28.81 | 59.55 → 29.89 | 13.68 → 0.55 | 13.56 → 0.38 | 2.32 → 2.52 | 2.60 → 2.99 |
| 50,000 | 195.84 → 122.23 | 274.45 → 128.01 | 77.05 → 3.26 | 77.32 → 3.03 | 13.06 → 15.83 | 15.84 → 18.17 |

Construction and replacement were faster. The largest list took about 2–3 ms longer to sort or filter. The probe measures row preparation and lookup in isolation. Rendering, image caching, playback and server synchronization are outside these numbers. The client caches the computed indices between changes. Verify interactive filtering separately on large libraries.

## Liked Songs in 0.2.0-alpha.7

The server list, the view with pending edits and the snapshot waiting to be saved now share each track's metadata. A change to a shared track makes a private copy. Adding a song to the library still records its own timestamp. The on-disk JSON format is unchanged.

A standalone Windows release probe compared the SavedTrack model from ef30c36 with the shared model. It parsed the same sample row independently for every song, then cloned the list twice while retaining all three lists. Each row included an artist, an album, three artwork URLs and a timestamp. The probe checked that both models encoded the same JSON. Values are medians of six fresh processes per case after one warm-up pair, alternating which version ran first.

| Rows | Server list only, MiB | With view, MiB | With view and snapshot, MiB | View copy, ms | Snapshot copy, ms |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 7.24 → 7.37 | 8.90 → 7.43 | 10.39 → 7.53 | 0.97 → 0.06 | 0.72 → 0.05 |
| 10,000 | 25.44 → 26.01 | 40.91 → 26.66 | 56.32 → 27.23 | 13.63 → 0.81 | 11.69 → 0.40 |
| 50,000 | 106.16 → 108.33 | 183.36 → 111.42 | 260.20 → 114.52 | 70.30 → 5.63 | 67.19 → 4.98 |

The extra allocation for each shared track costs a little memory before making any copies. The savings come from retaining multiple lists. These are working set samples from the probe. The client also holds display rows, images and playback state. Its total memory use depends on the library and the active screen.

## Background saves in 0.2.0-alpha.7

Home, the playlist list and Liked Songs now share a single background writer. It serializes one file at a time and keeps only the newest waiting snapshot per file, with at most three waiting files. Partial playlist pages still use their own ordered queue. Reads wait for previously accepted snapshots in the background. Normal shutdown drains the queue. Explicit sign-out discards waiting snapshots and joins the active write before removing the account caches.

A Windows debug probe queued a 10,000-playlist save followed by a command with an immediate local reply. The median time to the reply across seven fresh processes fell from 84.238 ms to 3.643 ms with the initial background writer. Both wrote 4,510,043 bytes. Median time through shutdown, which includes finishing the save, rose from 84.655 ms to 95.450 ms. The probe measured command scheduling without playback. It did not measure audio latency or the cost of constructing the snapshot on the UI thread.

The regression test `snapshot_writes_and_ordered_reads_do_not_block_other_commands` occupies the only blocking thread, submits five library versions and a dependent cache read, and requires the next unrelated command to reply before releasing the disk worker. The test then reopens the saved file and checks that the fifth version survived shutdown.

## Streaming account snapshots in 0.2.0-alpha.6

On 21 December 2026 a standalone Windows release build compared the account snapshot code at `749cebf` with the streaming version. Each process either saved a prebuilt list or loaded it from disk. Each synthetic row had a URI, title with Cyrillic text, album, artist, three artwork URLs and a duration. Both writers produced byte-identical JSON. The first pair warmed up the filesystem. Each value below is the median of six subsequent processes per case, alternating which version ran first.

| Rows | File, MiB | Operation | Previous peak working set, MiB | Streaming peak working set, MiB | Previous time, ms | Streaming time, ms |
| ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 10,000 | 4.19 | Save | 22.10 | 13.32 | 12.36 | 15.89 |
| 10,000 | 4.19 | Load | 16.22 | 12.02 | 11.13 | 18.16 |
| 50,000 | 20.93 | Save | 76.57 | 43.77 | 64.67 | 80.02 |
| 50,000 | 20.93 | Load | 57.11 | 36.23 | 58.29 | 93.71 |

The streaming path uses a buffered file on a blocking worker, saving the allocation for the whole encoded file. It takes longer to process the same data. In alpha.6 the backend waited for a save to finish before handling the next command. The probe includes the live model and process overhead in peak working set. It excludes the player, artwork textures, graphics driver and any copy of the model retained by the UI. Measure those separately before estimating whole-app savings.

## Spotirust and Spotifast on the same PC

On 15 December 2026 we compared [Spotirust 0.1.0](https://github.com/rstarway/Spotirust/commit/b9bbf3b) and [Spotifast 0.18.0](https://github.com/crmne/spotifast/commit/7a1ea4083723e237a96d580bd89741eef745c67a) on a GeForce RTX 4070 SUPER. Spotirust used more private RAM with the window open. It used about 70% less after 17 seconds in the background at 1280×800.

| Private working set, MiB | Spotifast | Spotirust | Difference |
| --- | ---: | ---: | ---: |
| Home · 1280×800 | 59.8 | 73.6 | +13.9 |
| Home · 2 seconds after closing | 56.3 | 53.7 | −2.6 |
| Home · 17 seconds after closing | 56.1 | 16.9 | −39.1 |
| Artist · 1280×800 | 60.9 | 75.2 | +14.3 |
| Home · 3840×2160 | 67.4 | 89.4 | +22.0 |
| Home · 3840×2160, 17 seconds after closing | 63.4 | 17.3 | −46.1 |

The [110 samples](memory-windows-2026-12-15.csv) include total working set, private commit and separate GPU counters. Differences use unrounded values. At 1280×800 the total working sets on Home were 116.3 and 141.8 MiB respectively. Dedicated GPU memory was 25.8 and 34.6 MiB while open, then 3.6 and 0 MiB in the background. At 4K the open windows used 122.3 and 93.6 MiB of dedicated GPU memory.

### Method and limits

Both Windows x64 builds used `cargo build --release --no-default-features --locked --features demo --bin spotifast`. Each ran on a private desktop with a fresh demo profile, the same 44 cached images, Russian UI and the paused `--demo-show playing-next` fixture. We passed `--demo-page home` or `--demo-page artist:art0` and fixed the window size with `--demo-size`. Logs confirmed OpenGL for Spotifast and Direct3D 12 for Spotirust. The comparison covers each client's default graphics path.

Two changes in disposable source copies kept the test isolated. Demo mode used the screenshot settings that disable media controls, sign-in restoration, autostart and tray integration. The shell returned `Closed::Hide` for a closed offline demo so its normal background loop could run without an Explorer icon. We sent WM_CLOSE to the test window and checked that it disappeared while the process remained alive. These measurements exclude real account sync, audio playback and the tray icon itself.

We sampled private resident pages with QueryWorkingSet, total working set and commit with GetProcessMemoryInfo, and graphics memory with Windows GPU Process Memory counters. Each open value is the median at 6–10 seconds after the window appeared. Background values use one sample at 2 seconds and the median at 15–19 seconds after closing. Home at 1280×800 uses the median of three fresh processes per client. The artist and 4K rows each use one process per client. Builds ran in the background during parts of the test. These figures cannot establish a leak or identify an allocation site.

### Same executable, different renderer

On the same PC we ran three more rounds of the paused Home fixture at 1280×800. Each round launched three fresh processes in a different order. The two Spotirust runs used the same experimental executable with a startup switch for OpenGL. The build included Vulkan support for a separate experiment. Logs confirmed the selected renderer in every run. These figures describe a development snapshot before the sidebar changes in `f411307`.

| Median, MiB | Private RAM open | Private RAM after close | Dedicated GPU open | Dedicated GPU after close |
| --- | ---: | ---: | ---: | ---: |
| Spotifast 0.18.0 · OpenGL | 59.88 | 56.87 | 25.83 | 3.63 |
| Spotirust · OpenGL | 61.32 | 57.14 | 25.78 | 3.64 |
| Spotirust · Direct3D 12 | 73.73 | 16.85 | 34.63 | 0.00 |

The [63 samples](renderer-comparison.csv) cover seconds 6–9 after opening and seconds 2, 10 and 11 after closing. The table uses the median of each run's open samples and the median of its last two closed samples, then the median across runs. A release build ran in parallel. GPU counters are reported separately because shared graphics memory can overlap process memory.

Switching Spotirust from OpenGL to Direct3D 12 added 12.41 MiB while open and saved 40.29 MiB after closing. At second 9, private pages in private memory regions accounted for 11.39 MiB of the difference. Private pages in executable and DLL mappings accounted for another 1.02 MiB. The region breakdown cannot distinguish driver allocations from application heaps. With both clients on OpenGL the open gap was 1.44 MiB. Keep Direct3D 12 as the default while investigating the active device and its allocations.

### Direct3D 12 descriptor capacity

We repeated the same paused Home workload with three values of `max_non_sampler_bindings` in the experimental executable. Each limit had three fresh processes. We rotated the order and used the same sample times as the renderer comparison.

| Descriptors | Private RAM open, MiB | Private commit open, MiB | Dedicated GPU open, MiB | Private RAM after close, MiB |
| ---: | ---: | ---: | ---: | ---: |
| 32,768 | 74.23 | 139.85 | 34.63 | 17.18 |
| 8,192 | 74.69 | 138.90 | 33.88 | 18.09 |
| 2,048 | 73.65 | 136.34 | 33.69 | 16.99 |

The smallest heap saved 0.94 MiB of dedicated GPU memory. The open private working sets overlapped across all three settings. Keep 32,768 descriptors for concurrent uploads and in-flight frames. Smaller heaps do not explain the observed difference between renderers.

## Home card preparation

Made for you, Your top mixes, New releases and Your top artists now borrow their lists from Home. Each shelf reads the current playback context once. A menu command copies the details it needs only when activated.

On 16 December 2026 a standalone Windows x64 harness compared the debug libraries before and after this change, starting from `6ab38e0`. It called `ui::home::show` in an offline 1280×800 egui context with demo data. Each process warmed up for 50 frames and measured the next 300. Eight pairs alternated launch order after compilation finished.

| Median across eight processes | Before | After |
| --- | ---: | ---: |
| Rust allocation requests in bytes per frame | 185,931 | 164,172 |
| Median frame preparation | 0.515 ms | 0.484 ms |
| 95th percentile frame preparation | 0.754 ms | 0.700 ms |

The counter sums allocation sizes and the requested new size on reallocation. It includes temporary buffers and excludes native allocations. The test measures CPU work without a renderer. It cannot establish how much resident RAM the Windows app saves.

### Home in a native Windows window

On 16 December 2026 we ran [24 paused Home sessions](home-memory-windows.csv) on the same RTX 4070 SUPER with Direct3D 12, Russian labels and 44 cached images. We used the [paired comparison](testing.md#compare-two-home-builds) with six-second rest intervals. Both instrumented release builds used `demo-memory`. A separate production build ran during the 1280×800 series. The 4K series ran without compilation.

| Window | Revision | Runs | Median private RAM open, MiB | Range, MiB | Median after settling, MiB |
| --- | --- | ---: | ---: | ---: | ---: |
| 1280×800 | 6ab38e0 | 4 | 74.72 | 73.61–75.38 | 17.62 |
| 1280×800 | c11f230 | 4 | 75.36 | 74.55–77.46 | 17.52 |
| 3840×2160 | 6ab38e0 | 8 | 85.29 | 83.47–89.35 | 17.79 |
| 3840×2160 | c11f230 | 8 | 85.82 | 83.10–90.51 | 17.30 |

Private RAM here means private resident pages. The first four 4K pairs put the newer build 3.81 MiB higher. Reversing the initial order for four more pairs put it 0.46 MiB lower. Across all eight pairs the medians of live Rust allocations differed by only 417 bytes at 4K. The lower allocation volume per frame did not translate into a measurable reduction in resident memory.

The probe reported zero idle redraws in every session. Median dedicated GPU memory was 34.63 MiB at 1280×800 and 93.64 MiB at 4K for both revisions. Dedicated and shared GPU memory returned to zero after each close. The demo excludes audio, real account updates and the tray icon.

## Home track preparation

Home now selects 16 distinct recent tracks before copying metadata. Top songs and recommendations keep every URI in playback order, including duplicates. They copy metadata for the first 10 and 20 rows respectively and move those tracks into the row widgets.

An isolated debug experiment counted allocation requests while preparing all three lists once. The harness used the same synthetic tracks in every list, each with a unique ID, URI, title, artist and album. It excluded fixture creation, rendering, images and network access. The old path cloned the full lists, then cloned each displayed song again for the two row sections. The new path used the selection helpers from `51ba686`.

| Tracks per list | Allocation calls before → after | Bytes requested before → after |
| ---: | ---: | ---: |
| 50 | 1,387 → 433 | 125,766 → 46,246 |
| 1,000 | 23,237 → 2,333 | 2,428,516 → 135,446 |

These are cumulative requests in the isolated preparation step. Most of the copies used to disappear within the frame. The figures cannot predict a drop in the process working set. The 1,000-track case is a stress fixture. Run `cargo test --locked --no-default-features --lib ui::home::tests` to check the display limits, selection order and complete playback queue.

### Paused Home in the Windows app

We ran the [Home control](testing.md#graphics-and-memory) on the same RTX 4070 SUPER. Each instrumented demo binary ran three times per renderer at 1280×800 with the same 44 cached images. We used a nine-second rest and the normal 16-second settling period. The [process and cache samples](home-memory.csv) label the original track preparation `baseline` and the limited copies `bounded`. OpenGL used the fallback path, including an unsuccessful Direct3D adapter selection. Compilation continued in the background.

| Median of three runs, MiB | Private RAM open | Private RAM settled | Live Rust requests open | Default heap allocated open |
| --- | ---: | ---: | ---: | ---: |
| Direct3D 12 before | 74.32 | 16.72 | 5.44 | 26.60 |
| Direct3D 12 after | 74.55 | 16.95 | 5.44 | 28.46 |
| OpenGL before | 63.79 | 59.21 | 5.98 | 18.11 |
| OpenGL after | 63.27 | 58.04 | 5.98 | 18.07 |

No run recorded extra idle draws after the first second. The working sets overlap across versions. The reduction in temporary allocations did not translate into a measurable reduction in steady RAM here. The first OpenGL launch of each binary used 116.93 and 117.16 MiB respectively, with 93.02 and 93.11 MiB still resident after closing. The later OpenGL launches stayed below 64 MiB while open. All six Direct3D runs released dedicated and shared GPU memory after closing.

The default heap includes allocations outside Rust. Its allocated bytes and the resident private pages measure different things and must not be added together. The larger Direct3D heap warrants a trace of native allocations. Neither the live Rust counters nor the descriptor experiment identifies the responsible allocation sites.

## Cover processing

[Build 98432b2](https://github.com/rstarway/Spotirust/commit/98432b2) releases the original cover as soon as the thumbnail is ready. RGB covers pass directly to egui. For RGBA covers the conversion reuses the pixel buffer.

| Square input → output | Peak before, MiB | Peak after, MiB |
| --- | ---: | ---: |
| RGB 640 → 640 | 4.30 | 2.73 |
| RGB 2048 → 640 | 30.36 | 18.36 |
| RGBA 2048 → 640 | 36.31 | 22.25 |
| RGB 2048 → 96 | 12.41 | 12.11 |

An isolated release-mode probe counted live bytes requested from Rust's system allocator above the pre-image baseline. It included the decoded input, temporary buffers and output, excluding compressed file decoding, allocator overhead and GPU uploads. We compared the output pixels with b9bbf3b for RGB and RGBA inputs at both sizes, each scaled to 96 and 640 pixels and blurred at 256 pixels. All 12 comparisons matched.

The savings occur while processing artwork. Across three new Home launches at 1280×800 the median private working set was 75.2 MiB. Two more runs alternating b9bbf3b and 98432b2 gave 73.71 → 73.72 and 74.51 → 73.93 MiB. This does not establish a steady-state improvement.

With three menu cycles per build, the median of the per-cycle p95 frame intervals was 4.14 ms before and 3.99 ms after. These are application timings on a private desktop. They do not measure display latency. One 4K run timed out waiting for a 300×130 window to disappear after closing. A repeat completed at 89.2 MiB open and 17.1 MiB in the background. The first timeout remains unexplained.

An [eight-cycle repeat](cover-restore-cycles.csv) with three-second pauses reproduced the [quick restore behavior](#why-quick-restores-can-look-expensive). Private resident memory after navigation rose from 89.7 to 109.9 MiB. Private commit went from 160.4 to 160.1 MiB. The estimated cover texture size stayed at 5,439,488 bytes while open and dropped to zero on every close. The final background sample reached 18.4 MiB. The [menu timings](cover-restore-frames.csv) include two idle redraws over eight pauses.

### Resizing a cover

When a sweep finds several sizes of a visible cover, it keeps every size painted in the last frame and the most recently used intermediate size for a quick reversal. The existing age and memory limits still apply. The test `resize_releases_intermediate_sizes_below_the_artwork_budget` simulates a 64-pixel thumbnail and a square cover growing from 256 to 640 pixels in 32-pixel steps. The estimated Direct3D 12 texture footprint drops from 12 to 3.25 MiB, retaining the 64, 608 and 640 pixel copies. A separate egui test verifies that the old texture is freed and reversing the resize reuses the previous texture ID.

Window resizing alone can leave a cover at a fixed size. In three Windows demo cycles from 760×520 to 3660×1940 and back, the estimated texture savings were 0, 0 and 0.25 MiB. A finer sweep through 14 steps showed no change. These figures describe cached textures, not process RAM.

### Renderer check after the resize change

On 15 December 2026 we ran four cycles of [build 147ab52](https://github.com/rstarway/Spotirust/commit/147ab52) at 1280×800 with 44 cached images and three-second pauses. The first and last cycles included an extra 16 seconds in the background. The OpenGL run used the simulated Direct3D initialization failure. A release build ran in parallel.

| Private working set, MiB | First open after navigation | Fourth open | Final background |
| --- | ---: | ---: | ---: |
| Direct3D 12 | 88.9 | 102.8 | 17.0 |
| OpenGL fallback | 122.1 | 103.1 | 94.0 |

The window caches reported zero encoded bytes, texture bytes and row bytes on every close. OpenGL held substantially more background RAM than in the earlier run below. The cause remains open. The two runs differ in build and instrumentation.

## Artist navigation and menu input

This diagnostic run used the Windows **debug demo** with sample data, an RTX 4070 SUPER and a private Windows desktop. A release build was compiling in the background. Use the results to reproduce behavior within this configuration. The optimized memory figures above come from a different build.

Each cycle opens the three-dot menu twice and navigates between pages. Timings in milliseconds run from the injected button release to egui output. They exclude presentation and physical display latency. Each row starts a new process. Empty refers to the demo artwork cache at launch. System and driver caches were left intact.

| Renderer | Artwork | Cycles | First open in cycle 1 | Second open in cycle 1 | Median first open | Median second open | Highest per-cycle p95 frame interval |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Direct3D 12 | Seeded | 6 | 5.73 | 9.41 | 5.36 | 3.97 | 5.85 |
| OpenGL | Seeded | 6 | 4.33 | 3.13 | 4.47 | 3.15 | 7.13 |
| Direct3D 12 | Empty | 2 | 6.05 | 5.26 | 5.75 | 4.54 | 4.90 |
| OpenGL | Empty | 2 | 6.19 | 5.03 | 6.28 | 4.72 | 8.31 |

With seeded artwork, both renderers recorded zero additional idle draws in the measured part of the four-second pauses. With empty caches, Direct3D 12 recorded four additional draws over two cycles and OpenGL recorded zero. Direct3D 12 private bytes after settling were 32.01 MiB at the first close and 32.20 MiB at the sixth. The active working set rose from 191.08 to 215.23 MiB. Two private regions accounted for 22.94 MiB of that rise and were absent from the final settled sample. The region snapshots cannot identify the allocator.

OpenGL retained 126.36 MiB of private bytes, 3.64 MiB of dedicated GPU memory and 20.64 MiB of shared GPU memory at the sixth settled sample. Both GPU counters returned to zero on Direct3D 12. Check the fallback context lifetime before tuning artwork limits. A separate Direct3D 12 resize test covered 760×520 through 3660×1940 twice. A fixed 3840×2160 capture tests layout separately from native window resizing.

To repeat, use the [Windows runtime probe](testing.md#graphics-and-memory) with `cargo build --locked --no-default-features --features demo --bin spotifast` and `CARGO_PROFILE_DEV_DEBUG=0`. Use 1280×800, `--rest-seconds 4`, `--cycles 6 --warm-from <prior-demo-run>` or `--cycles 2` with a fresh directory. Select `--require-dx12 --require-gpu-release` or `--no-dx12`. For the two resize cycles omit the size, seed the artwork and use `--resize --rest-seconds 3`.

## Window lifetime on the OpenGL fallback

On 20 December 2026 the optimized Windows `demo-memory` build ran at 1280×800 on an RTX 4070 SUPER. Each process visited the same pages twice, with a three-second pause and an extra 16 seconds after closing each window. The controls reused the same 31 cache keys. In the one-pixel runs only the test profile's image contents changed. The table shows the second cycle in MiB. Ranges cover three separate processes per OpenGL variant. Builds ran in parallel with some measurements.

| Renderer and artwork | Private working set open | Private working set after close | Private commit after close | Dedicated / shared GPU after close |
| --- | ---: | ---: | ---: | ---: |
| Direct3D 12, normal | 90.76 | 17.10 | 29.79 | 0 / 0 |
| OpenGL, normal | 67.97–101.88 | 59.14–93.44 | 86.70–122.76 | 3.64 / 20.64–24.64 |
| OpenGL, one pixel | 64.53–65.82 | 56.00–57.46 | 81.18–85.85 | 3.64 / 18.64 |
| No native renderer, normal | 13.66 | 9.35 | 17.82 | 0 / 0 |

All 18 OpenGL windows across the six paired runs and a separate six-cycle run had a current WGL context at creation, no current context on the calling thread after return and zero strong references to the observed glow context. The sixth close settled at 62.83 MiB private working set and 89.70 MiB private commit. Each close cleared encoded artwork, scaled textures and row caches. Tracked Rust allocations after close were about 2.86 MiB in both OpenGL variants.

The first pair differed by 35.98 MiB of private working set after close. The next two pairs differed by 3.14 and 6.83 MiB. Smaller artwork alone cannot explain the high first reading. A standalone WGL test with no application code also retained GPU allocations after deleting the context. These checks do not attribute every remaining allocation to the driver. Keep normal artwork quality and investigate the larger private regions separately.

## Earlier renderer tests

On 14 December 2026 we ran the [0.1.0 development build](https://github.com/rstarway/Spotirust/commit/08463950a85d56255307e0554e0565e131dfd3bc) on Windows x64 with a GeForce RTX 4070 SUPER and NVIDIA driver 621.47. The demo used a paused track, a sample library and 44 cached images. We used the same executable and artwork for every row.

## What stays in RAM

All values are in MiB. The **private working set** counts resident pages unique to Spotirust. The **total working set** includes shareable pages such as mapped libraries. The last column tracks dedicated graphics memory separately.

| Renderer and window | Phase | Private working set | Total working set | Dedicated GPU |
| --- | --- | ---: | ---: | ---: |
| Direct3D 12 · 1280×800 | Open | 82.5 | 152.4 | 42.6 |
| Direct3D 12 · 1280×800 | After 2 s | 59.7 | 110.1 | 0.0 |
| Direct3D 12 · 1280×800 | After 17 s | 18.0 | 68.8 | 0.0 |
| Direct3D 12 · 3840×2160 | Open | 88.7 | 158.6 | 105.6 |
| Direct3D 12 · 3840×2160 | After 2 s | 62.8 | 113.7 | 0.0 |
| Direct3D 12 · 3840×2160 | After 17 s | 17.4 | 68.3 | 0.0 |
| OpenGL · 1280×800 | Open | 66.4 | 125.8 | 29.8 |
| OpenGL · 1280×800 | After 2 s | 60.4 | 119.8 | 3.6 |
| OpenGL · 1280×800 | After 17 s | 58.9 | 118.3 | 3.6 |

The window releases its renderer when it closes. Windows and the graphics driver can take several seconds to return memory. In every background sample, the counters for encoded artwork, scaled artwork and track rows were zero. Disk caches remain available for the next window.

The figures are medians from three open windows, three early background samples and two longer waits after the first and last close. The early and late private memory snapshots are taken about 2 and 17 seconds after closing. The other counters use the final samples of each phase. See [counter definitions](testing.md#read-the-results).

The probe runs on an isolated desktop with account restoration, media controls, the tray icon and startup registration disabled. It exercises the same window teardown used by close to tray. Allocation tracking adds overhead. A signed-in session with playback, different drivers or a larger library can use more memory.

## Why quick restores can look expensive

We repeated the 1280×800 test with [build 86ea381](https://github.com/rstarway/Spotirust/commit/86ea3818b1ac9045ccc3ce1dc0a9a4ec9725dd85), the same GPU and 44 cached images. Each cycle opened the menu twice, visited five pages, paused, closed the window and paused again. The first and last cycles included another 16 seconds in the background.

| Direct3D 12 run | First open | Last open | Last close | After the extra wait |
| --- | ---: | ---: | ---: | ---: |
| 12 cycles with 3-second pauses | 92.7 | 111.7 | 86.3 | 17.8 |
| 3 cycles with 10-second pauses | 86.5 | 86.6 | 18.4 | 18.4 |

These are private working sets in MiB. The last close column samples about one second before the regular pause ends. In all five background intervals long enough to observe it, private commit fell below 40 MiB about six seconds after closing. The shorter pauses usually ended before that drop. Dedicated GPU usage reached zero in every background sample. The five-cycle headless control stayed between 13.7 and 14.1 MiB while open.

The timing depends on the system. These measurements do not identify which native component retained the pages or predict memory use during playback. To reproduce them, use the commands below with `--cycles 12 --rest-seconds 3`, then `--cycles 3 --rest-seconds 10`. For the control, use `--headless --cycles 5 --rest-seconds 3` without `--require-dx12`.

### Why the Windows build releases the device on close

On 15 December 2026 a standalone wgpu probe on the same PC reproduced part of the growth without a window or Spotirust data. Creating and dropping five Direct3D 12 devices raised the private working set measured just after device creation from 45.1 to 59.4 MiB. Seven seconds after the last drop it measured 4.8 MiB. Rebuilding the egui renderer five times on one device stayed close to 48 MiB. These results identify a repeatable trigger. They cannot distinguish driver allocations from runtime allocations.

We compared the shipping behavior with two experimental builds that kept the device for up to four seconds after a rapid second close. Each ran eight 1280×800 cycles with two-second pauses, 44 cached images and no concurrent build. The [cycle measurements](rapid-restore-comparison.csv) cover the first frame drawn by the app and the interval between menu frames. Timings below are medians for cycles 4–8, when the prototypes reused a device. They exclude display latency. Memory is the private working set in cycle 8.

| Device policy | First draw | Menu interval p95 | Open | Short pause | Long pause |
| --- | ---: | ---: | ---: | ---: | ---: |
| Release on close | 227.4 ms | 4.00 ms | 113.3 MiB | 87.0 MiB | 17.6 MiB |
| Reuse, one frame in flight | 23.7 ms | 7.06 ms | 108.4 MiB | 103.6 MiB | 18.0 MiB |
| Reuse, two frames in flight | 23.4 ms | 4.17 ms | 115.2 MiB | 106.3 MiB | 18.4 MiB |

Both prototypes held about 21.9 MiB of dedicated GPU memory during quick closes. The larger queue also produced a 22.3 ms menu interval in one cycle. The faster first draw did not justify the cost in background memory and frame pacing. Neither prototype is enabled in the release build.

## Repeat the test

Use the [Windows build prerequisites](../README.md#build-from-source), x64 Python 3.10 or later and pywin32. Run from the repository root with fresh output directories. The first run populates the demo artwork cache at 4K. Record how many images were available locally before comparing runs.

```powershell
cargo build --release --locked --no-default-features --features demo-memory --bin spotifast
$probe = "packaging/windows/test-spotirust-runtime.py"
$exe = "target/release/spotifast.exe"
$seed = "target/seed-4k"
python $probe $exe $seed 3840x2160 --cycles 1 --require-dx12
$common = @("--warm-from", $seed, "--cycles", "3", "--rest-seconds", "3")
python $probe $exe target/dx12-1280 1280x800 --require-dx12 @common
python $probe $exe target/dx12-4k 3840x2160 --require-dx12 @common
python $probe $exe target/gl-1280 1280x800 --no-dx12 @common
python $probe $exe target/quick-restore 1280x800 --cycles 8 --rest-seconds 2 --require-dx12 --require-gpu-release --warm-from $seed
```

Use `--require-gpu-release` on a machine where the Windows GPU counters work and the driver releases all graphics memory on close. It checks for measured usage while open and zero dedicated and shared bytes in the last three samples of each background interval. A failure on another driver warrants checking `process.csv` before drawing conclusions about leaks.

Each cycle opens the top-left menu twice and visits Home, a playlist, an album, Liked Songs and an artist five times each. The app then pauses with the window open, closes it and waits in the background. The OpenGL test simulates unavailable Direct3D 12 and checks that fallback happens once per process.

In each `cycles.csv`, group by `phase` and take the median of `private_ws_MiB`, `working_MiB` and `dedicated_MiB`. Use `idle` for the open window, `hidden` for the first background interval and `settled` for the longer wait. The similarly named `private_MiB` column measures private commit, which includes pages outside RAM.

`private-blocks.csv` groups private resident pages in Windows `MEM_PRIVATE` regions by allocation base. Each location has a run-local number. Compare snapshots within one run using `cycle`, `phase` and `location`. A missing location contributes zero resident bytes. Windows can reuse a location, so a matching number cannot prove that the original allocation survived. The sum matches the `private_bytes` column for the `private` row in `residency.csv`. Private pages in mapped files and images are counted separately there.

On 15 December 2026 we ran six cycles of build 98432b2 at 1280×800 with three-second pauses. Private working set with Direct3D 12 rose from 89.2 to 108.9 MiB. The two locations with the largest increases accounted for 17.1 MiB of the change. Neither had resident pages left at the final background snapshot, when the process used 17.1 MiB. In the headless control the open samples started at 14.0 MiB and ended at 13.8 MiB. These measurements narrow the investigation to the native window path. They do not identify a specific allocator or driver.

## Packaged sign-in window

On 14 December 2026 we tested the [Windows executable](https://github.com/rstarway/Spotirust/commit/0c0487e2c152b82fb8fdbb16c9c9cd6dbd21911e) with empty profiles on private desktops. The first snapshot follows a restart with no pending link. The second follows 20 launches that passed a playlist link to the same window. We dismissed each link through Windows UI Automation. Playback stayed stopped at the checkpoints.

| Copy | Private working set (MiB) | Total working set (MiB) | Private commit (MiB) | Idle CPU (% of one logical processor) |
| --- | ---: | ---: | ---: | ---: |
| ZIP, Russian | 66.68 → 66.86 | 140.34 → 140.79 | 126.04 → 126.12 | 0.00 → 0.31 |
| Staged install, English | 66.54 → 66.86 | 140.04 → 140.62 | 125.02 → 125.23 | 0.00 → 0.00 |

Private commit includes memory that may be on disk. Each CPU sample spans five seconds after a two-second settling period. The [first-run test](testing.md#packaged-first-run) uses a temporary portable profile for each copy and skips shell registration. The results describe a signed-out window under automation. They do not predict memory use during playback or establish long-term stability.

### Sign-in window during monitor changes

On 21 December 2026 the [Windows display probe](testing.md#packaged-window-measurements) exercised the archived alpha.9 executable and a newer release build on a private desktop. Both builds used locked dependencies with default features disabled. Each run started with an empty Russian profile. The window moved from 1250 × 800 on the first display to 1068 × 800 on the second and back. Both displays reported 96 DPI.

| Run | Source | Private resident MiB at each stop | Total working set MiB at each stop | UI work p95 | Interval between consecutive input frames p95 |
| --- | --- | --- | --- | ---: | ---: |
| 1 | [506c450](https://github.com/rstarway/Spotirust/commit/506c450bc526d6e97537e6e2e5e0f8c5aab405fc) | 71.45, 71.06, 71.64 | 156.35, 155.96, 156.54 | 139 µs | 4.85 ms |
| 2 | [f6191fd](https://github.com/rstarway/Spotirust/commit/f6191fdb1229e659ceba2d9ff58c36e4e90e212f) | 71.20, 71.79, 71.87 | 156.07, 156.66, 156.74 | 143 µs | 4.06 ms |
| 3 | f6191fd | 71.26, 71.58, 70.82 | 156.11, 156.43, 155.67 | 139 µs | 4.41 ms |
| 4 | 506c450 | 71.58, 71.87, 70.98 | 156.48, 156.77, 155.88 | 134 µs | 4.09 ms |

The median private resident values differed by less than 0.1 MiB across six samples per build. The ranges overlap. The probe posts mouse moves to the test window and times UI processing before presentation. These runs cannot establish a change in physical input latency, memory during playback or behavior across different display scales.

## Large collections

On Windows x64, hiding one track used to copy every loaded row in the playlist. Each row occupied 640 bytes before counting heap allocations for titles, artists and artwork URLs. For 10,000 loaded rows, the duplicate vector alone cost at least 6.10 MiB. The UI now checks visibility in the current playlist when preparing playback and drawing rows. A track stays available in other playlists.

The app keeps up to two tables. Each table owns its filtered indices, playback positions and URI lists. Eviction drops the cache's references. An active playback queue can still own its copy of a shared reference. Liked Songs uses the account context when available and builds a fallback URI list only when necessary.

### Filter timing

On 16 December 2026 a local optimized Rust harness compared the filter loop from `f344b4f` with the reusable buffer on the same 10,000 rows from `make_large_tracks`. In the mixed case, every second track had a Russian title. Each round ran nine queries against each implementation, alternating which ran first. All result indices matched.

| Track titles | Previous | Reusable buffer |
| --- | ---: | ---: |
| English | 2.85 ms | 0.54 ms |
| English and Russian | 3.86 ms | 1.65 ms |

Values are the median of 21 rounds, each averaged over nine queries. The harness measured filtering alone, excluding sorting, rendering, network requests and window events. These figures do not measure keypress latency or the process working set.

## Repeated navigation without a renderer

On 14 December 2026 the [Windows library test](https://github.com/rstarway/Spotirust/blob/fc8116d19d246221a4e18c9a5dbde26f70b13b31/src/demo.rs#L2676) ran 1,000 cycles in a separate process. Each cycle visited Home, a playlist, an artist, an album and Liked Songs ten times each. It rendered three egui frames per visit and recreated the UI context after each cycle. The mock player stayed paused. The table row cache reported zero retained bytes at every teardown.

The table shows median **total working set** in the debug test process, measured immediately before and after dropping the UI. This test has no native window, GPU surface or tray icon. Use the [renderer measurements](https://github.com/rstarway/Spotirust/blob/main/docs/performance.md#what-stays-in-ram) for the cost of a rendered window.

| Cycles | After navigation | After dropping the UI |
| --- | ---: | ---: |
| 1–100 | 70.81 MiB | 66.49 MiB |
| 101–200 | 71.40 MiB | 67.26 MiB |
| 401–500 | 72.08 MiB | 67.93 MiB |
| 701–800 | 72.57 MiB | 68.33 MiB |
| 901–1,000 | 72.28 MiB | 68.00 MiB |

From cycles 101–200 to 901–1,000, the median changed by +0.88 MiB after navigation and +0.74 MiB after teardown. The full run covered 50,000 page visits and 150,000 frames. It cannot rule out leaks during longer playback or in a graphics driver.

### After bounding the collection view cache

On 16 December 2026 the same probe completed 1,000 cycles in the debug build with the `demo-memory` feature. All 1,000 teardowns left zero bytes in the table cache. The mock player remained paused. The table reports median total working set in MiB.

| Cycles | After navigation | After dropping the UI |
| --- | ---: | ---: |
| 1–100 | 71.45 | 66.85 |
| 101–200 | 72.29 | 67.26 |
| 401–500 | 72.96 | 68.31 |
| 701–800 | 73.38 | 67.94 |
| 901–1,000 | 72.70 | 68.25 |

The last block was 0.41 MiB above cycles 101–200 during navigation and 0.99 MiB above them after teardown. The probe ran alongside a release build. It checks cache lifetime under repeated navigation. It does not isolate a change in native window memory.

Run the test alone so other tests cannot affect the process counters.

```powershell
cargo test --locked --no-default-features --features demo-memory --lib demo::tests::offline_navigation_memory_probe -- --ignored --exact --nocapture --test-threads=1
```

### Playlist cover and banner comparison

The Windows demo opened the same paused 40-song playlist on a private desktop with the same disk cache. Each layout ran once per resolution in a fresh process. The instrumented debug build used Direct3D 12 on a GeForce RTX 4070 SUPER. The idle and background intervals lasted eight seconds each, followed by a 16-second settling interval. All memory columns use MiB.

| Client size | Artwork | Private working set open | Private working set settled | Tracked artwork textures open | Dedicated GPU open | Shared GPU open |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1500 × 900 | Square | 98.25 | 19.96 | 3.81 | 42.66 | 46.57 |
| 1500 × 900 | Banner | 97.64 | 20.34 | 4.38 | 42.66 | 46.57 |
| 3840 × 2160 | Square | 103.32 | 21.34 | 5.06 | 98.67 | 46.57 |
| 3840 × 2160 | Banner | 101.87 | 21.35 | 8.94 | 99.11 | 46.57 |

Each sample had no pending artwork at idle. All four runs released tracked textures, encoded artwork, cached table rows and both GPU counters after closing the window. The measured texture difference includes changes to which rows fit below the header. One pair per size cannot establish a working set advantage. Use these numbers to check cache lifetimes. Measure signed-in release builds separately.

In a longer run with the banner at 1500 × 900 the probe counted 30 idle draws during a 43-second pause. The newest demo track starts at 30 seconds old. Its age label changes once per second until it reaches one minute. The median sampled CPU and GPU readings at the end of the pause were zero. To measure a fully stationary screen without relative date changes, use the Home control.

### Episode list rendering

Run `cargo test --locked --no-default-features --lib episode_lists_keep_the_same_visible_rows_with_large_libraries -- --nocapture --test-threads=1` on Windows. The offline debug fixture uses an 820 × 960 viewport and accessibility output. Each sample follows two warm-up frames. The table shows median microseconds over eleven frames, including the extraction of painted labels.

| View | Episodes | Before (µs) | After (µs) |
| --- | ---: | ---: | ---: |
| Saved episodes | 50 | 190 | 150 |
| Saved episodes | 5,000 | 3,701 | 141 |
| Show | 50 | 160 | 116 |
| Show | 5,000 | 3,746 | 115 |

Both views used to copy every loaded episode before laying out visible rows. The show page now borrows its list and the saved view copies only rows it draws. The test compares the visible labels for both sizes. It sets no hardware-specific timing threshold. These samples exclude network access, GPU presentation and the rest of the window. They cannot establish overall frame rate or memory usage.
