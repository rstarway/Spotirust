# Windows testing

Start with the [standard checks](../CONTRIBUTING.md#checks). Run the following tests separately from the repository root. They use Windows components or hardware that CI does not exercise.

Keep a separate Cargo target directory for each checkout, including temporary copies of the same version. Sharing one can reuse a test executable from the other checkout. If the reported test counts disagree, check the compiler's source path and rerun with a fresh target directory.

The UI and authorization tests use isolated temporary profiles. When a test examines files after shutdown, keep its profile alive until the last assertion. Release any file locks and drain pending writes before deleting the profile. For a cleanup check, point TEMP and TMP at a new empty directory for the test process and inspect it after exit.

To check worker lifetime during repeated app creation, run the focused regression, then observe the test process while the larger suite runs.

```powershell
cargo test --locked --no-default-features --lib dropping_the_app_stops_the_worker
cargo test --locked --no-default-features --features demo-memory --lib -- --test-threads=4 app::tests:: demo::tests:: ui::
```

Record thread count and private memory for the library test executable. The worker keeps a command sender for asynchronous replies, so releasing the UI sender alone cannot end the receive loop. Look for threads accumulating as each fixture finishes. This workload creates hundreds of independent instances. Use the packaged window measurements below for the memory cost of one player.

Two library tests can open the system's default audio output. To leave that device alone, run the library suite with those two tests filtered out. Run them separately on a test machine with a known local output.

```powershell
cargo test --locked --no-default-features --lib -- --skip sink::tests::starting_without_a_device_is_an_error_not_a_panic --skip sink::tests::pause_stops_the_device_and_play_starts_it_again
```

## Local playback controls

These tests use simulated devices and a loopback WebSocket. They do not open an audio output.

```powershell
cargo test --locked --no-default-features --lib local_output_only
cargo test --locked --no-default-features --lib volume_reaches_only_the_bound_loopback_player
cargo test --locked --no-default-features --lib pending_album_queue_cannot_survive
```

For the hardware pass, use an isolated test account with no active remote session. Check the Windows output and any per-app override before starting. Stop if the output changes.

1. With Soloist paired and paused, enable **Local only until exit**. Lower the volume and confirm the new level survives a player refresh before pressing Play.
2. Check that the position advances on this PC, seek and pause. Compare the device and position before and after opening a playlist from Discord.
3. Close to the tray and reopen. Check that the mode is still selected. With playback paused, disconnect Soloist. A failed command must leave the player paused and clear any pending indicator.
4. Quit and reopen. The mode should be off. Confirm the original volume can be restored while paused.

## Setup and sharing

Run `python packaging/windows/test-spotirust-setup.py` with Python 3.10+ and Inno Setup 6 installed under `%LOCALAPPDATA%\Programs`. This builds a test executable with the same registration code. The staged installer and uninstaller use a temporary directory and a unique registry subtree. They skip shortcuts and player launch.

The test first runs the staged installer in verification mode. It checks all four payload hashes and confirms that no installation directory, link handler or startup entry appeared. The normal install must then produce the same executable, license, third-party notices and icon byte for byte. Uninstall must remove these files and preserve an unrelated file.

The registry checks cover upgrades, opt-out, transaction rollback, startup set in Settings, switches between tray and windowed startup, and legacy backups shared by two copies. They also verify that custom commands and the simulated Windows app choice survive removal.

Verify the release binaries, real Windows app choices and browser prompts separately.

To check a public short link, set `SPOTIRUST_QA_SHARE` to its HTTPS URL and `SPOTIRUST_QA_URI` to the expected Spotify URI. Run `cargo test --no-default-features --lib live_public_share -- --ignored`. This test resolves the address without signing in or playing audio.

## Link navigation

These tests use local fixtures and an isolated instance channel. They do not change Windows defaults or launch Discord.

```powershell
cargo test --locked --no-default-features --lib pasted_chat_links
cargo test --locked --no-default-features --lib multiple_pasted_links
cargo test --locked --no-default-features --lib pasted_links_preserve_case
cargo test --locked --no-default-features --lib chat_links_wait_for_enter
cargo test --locked --no-default-features --lib editing_search_supersedes
cargo test --locked --no-default-features --lib cancelling_a_share_in_search
cargo test --locked --no-default-features --lib search_links_cannot_steal
cargo test --locked --no-default-features --lib a_second_launch_hands_its_link
cargo test --locked --no-default-features --lib scheme_case_does_not_change_ids
cargo test --locked --no-default-features --lib a_forwarded_link_reveals
cargo test --locked --no-default-features --lib interrupted_login_keeps
cargo test --locked --no-default-features --lib pending_login_link_is_private
cargo test --locked --no-default-features --lib windows_links::tests
cargo test --locked --no-default-features --test windows_handoff
```

After building the Windows package into `dist`, run the same process test with the release executable.

```powershell
cargo test --locked --no-default-features --test windows_handoff -- --ignored --exact packaged_windows_launch
```

The packaged first-run check also runs this receiver test against the executable extracted from the ZIP. It checks the exact query and category after forwarding, including escaped slashes, then exercises the sign-in window with twelve forwarded links per language. The profile cases cover both the browser bookmark URI and a localized HTTPS address with an encoded name. The cold starts include the Settings sample search through the web router. After dismissing a direct playlist link, the same playlist must open again through the router.

Use Playwright with the installed browsers to check the bookmark in English and Russian. Run each command on a machine with the corresponding browser.

```powershell
python packaging/windows/test-browser-bookmark.py --browser chrome
python packaging/windows/test-browser-bookmark.py --browser msedge
```

These checks evaluate the generated bookmark against local URL fixtures. They verify the outgoing URI, including the 128-byte profile limit and rejection of encoded separators. They do not open external protocols. Check the real browser prompt and Discord handoff separately.

The test copies the client and a receiver into a temporary directory. A portable marker gives the pair its own instance channel. A read-only probe confirms the receiver before the first link launch. Each valid link must enqueue exactly one navigation command. The receiver never starts playback or resolves short links. The test covers the process boundary after Windows passes an argument to the player. Browser prompts, Discord and the Windows protocol association need separate checks.

Open the same playlist twice, once with the device picker open and once with the command palette open. Each link should reveal the playlist. Back should return to the previous page in one step.

### Installed and extracted copies

Close Spotirust and Spotifast first. Use an idle test profile with verified copies of the same build. Set `SPOTIRUST_QA_INSTALLED` and `SPOTIRUST_QA_EXTRACTED` to the absolute paths of the installed and freshly extracted `Spotirust.exe` files. Leave both directories free of portable markers.

```powershell
cargo test --locked --no-default-features --test windows_handoff -- --ignored --exact shared_install_and_zip
```

This opt-in test briefly occupies the normal per-user instance channel. Avoid other launches during the test. Both executables must read the same random marker before either can send a link. Each must then deliver exactly one playlist navigation command for both the URI and router invocation. This checks shared routing without opening the real library or exercising profile migration.

### ZIP profile decision

Keep one Windows profile for the installer and the extracted ZIP in 0.2.0. The archive produced by `build-spotirust.ps1` contains the executable and two license files. It omits the `spotifast-portable.txt` marker. Moving just the ZIP to another PC does not carry the original PC’s profile.

Adding a marker would change more than storage location. In fastframe-dirs 0.19, the first writable launch can copy configuration and state to a sibling folder. The exclusions in `src/paths.rs` cover instance files and selected logs. Local history and account state could travel with the folder. The adoption code in `src/credentials.rs` assigns a separate credential profile. Sign-out in one copy would then leave the other copy signed in. An unwritable folder can fall back to the installed profile. A marked copy can also acquire a separate instance slot and miss links intended for the running player.

The credential tests use a fake store to check adoption, retry after a failed copy, moving the folder and independent sign-out. The installer workflow checks both unmodified packages against the same receiver. It compares a unique status token, then requires exactly one navigation command per playlist URI and HTTPS link. The isolated first-run tests add a marker and empty data folders only inside their disposable fixtures.

For a future separate profile, offer an empty profile by default. Require consent before importing a list of selected settings. Leave history and credentials behind, require a new sign-in, report an unwritable destination before opening any account and define which running instance owns external links. Test interruption, removal, moving the folder and switching accounts before shipping that mode.

### Optional web routing

On a Windows profile with a supported browser selected for HTTP and HTTPS, set `SPOTIRUST_QA_WEB=1` for the installer lifecycle test. It reads the current browser identifiers. The fixture simulates an active router, checks that removal is refused, then simulates a browser selection and checks independent removal, upgrade and uninstall. The receiver checks the packaged `--route-web` invocation separately from the standard player command.

To check real browser forwarding after registration, run `python packaging/windows/test-spotirust-forward.py`. This opens one tab in the recorded HTTP browser using the packaged player and a temporary loopback listener. The test checks the exact path, case and encoded query, including Unicode. Close the tab after the check. It bypasses Windows default selection and does not test HTTPS, fragments or Discord.

For an end-to-end check, use a disposable profile. Select Spotirust Links for HTTPS, open a playlist from Discord, then a non-music website. Verify the player receives only the playlist and the browser receives the complete other address. Confirm that Spotify sign-in still opens in the browser. Restore the original browser before removing the router.

### Store app handoff

On Windows with Spotify installed from the Store, record the initial browser, SPOTIFY player and **Apps for websites → Spotify → open.spotify.com** switch. Leave **open-local.spotify.com** untouched. Accept integration in Setup and confirm HTTPS and SPOTIFY in Windows. Test a Discord playlist before and after disabling the website switch.

Build `32fc669` opened the Store client while the website switch was on. With that switch off, the same Discord link opened the requested playlist in Spotirust both in the foreground and from the tray. The process ID, paused track and position stayed the same. This was an existing account. Check a fresh installation and cold start separately.

During removal, restore the previous choices. Try cancelling with one browser association still active. Confirm the player remains installed. Repeat removal, restore the remaining association, and check a regular website and a playlist after removal.

### Windows and browser handoff

**Isolated browser check, December 17, 2026.** Chrome 159 and Edge 160 each handled eight test destinations on Windows. The offline fixture used a temporary protocol, with a different name for every case. The real Spotify association stayed unchanged.

| Scenario | Chrome and Edge |
| --- | --- |
| Decline the external app prompt | No delivery |
| Accept the prompt | The receiver got the exact URI, including mixed-case IDs and the encoded Cyrillic query |
| Start the signed-out player with a playlist, track, album, artist, show, episode or Liked Songs | The sign-in screen identified the destination type |
| Start with a search URI | The sign-in heading omitted the query |
| Dismiss the link and launch again with the same URI | The original process showed the prompt again. Playback status remained stopped |

The fixture replaced only the temporary scheme with `spotify:` and passed the URI to the packaged executable from build `3146911` in an empty profile. It did not test a Discord click, Spotify’s web page, the installed default player or navigation after sign-in. Use the following steps for the live check.

1. In a disposable Windows profile, record the current player for `spotify:`. Pause playback and note the selected device.
2. Choose links only at the end of a fresh install. Check that Setup reports the current association without opening Windows Settings. If another player remains selected, use **Windows settings** in Spotirust to select Spotirust for **SPOTIFY**. Return to Spotirust and verify that the status updates without pressing **Check again**.
3. Open an existing public playlist link from Discord. If the browser opens, use the playlist's **…** menu and choose **Open in desktop app**. Record any browser prompt. If the command is missing, test pasting the link into search separately and mark browser handoff unverified.
4. Verify the playlist in the existing Spotirust window, then repeat from the tray. Check that playback remains paused and the selected device stays the same.
5. Restore the original Windows choice if you changed it manually, then select **Restore previous handler**. Verify that the original player opens the playlist.

In search and Ctrl+K, submit one formatted Spotify link. Keep the case of the ID. A repeated short link should reuse its pending lookup. A search followed by a playlist in the same frame should leave the playlist open. Check the real browser prompt separately with Spotirust closed, in the tray and already visible.

## Local history on a shared PC

Run these checks without a Spotify account or an audio device.

```powershell
cargo test --locked --no-default-features --lib -- play_history_follows_verified_accounts reset_data_forgets_local_plays storage_shows_measured_sizes saving_from_the_ui_thread
```

Check delayed writes and retry handling in a temporary state directory.

```powershell
cargo test --locked --no-default-features --lib -- history_clear play_history_follows sign_out_ cache_removal_warning history::tests
```

The account-switch test pauses the file writer and delivers both success and failure after a second account loads. The second account should see no success message or active clearing indicator for the first account. A failure should produce an anonymous warning. On Windows another test opens a real temporary file without delete sharing, requests a clear and signs out. The original file must survive the failed replacement. Releasing the lock and retrying under the original account should save an empty list. A retry must preserve the outcome of the earlier write for a pending confirmation.

Run `cargo test --locked --no-default-features --lib sign_out_before_confirmation` to cover closing the window between the sign-out request and its confirmation. The test saves a session, signs out and submits a late search and queue update before the exit save. The queue panel preference should survive. The account ID, queue entries, resume track and search history should be absent.

Exercise the account boundary in the same window with the isolated library tests.

```powershell
cargo test --locked --no-default-features --lib -- liked_filters_follow liked_filter_and_edit a_changed_verified_user switching_listeners_drops a_new_listener_drops
```

These tests cover sign-out and a direct change of verified Spotify ID. They also check a repeated identity response and a delayed response after reconnecting. In a live account switch, type a distinct filter in Liked Songs, sign out, then open Liked Songs in the second account. Verify that the field is empty, Ctrl+Z cannot bring back the previous query and the list only contains the second account's songs. Check the command palette and playlist picker for old selections.

For a live test, use two test accounts in a disposable Windows profile. Record a different local play for each. Check the Recent tab and the file shown under **Settings → Storage** after each switch. Clear the second account's local history and restart. The first account should still have its own local play. Distinguish local entries from recent plays supplied by Spotify. Leave any older shared `history.json` untouched.

## Packaged first run

Run the link and sign-in regressions before packaging.

```powershell
cargo test --locked --no-default-features --lib -- warm_login_links replacement_login_link interrupted_login_keeps pending_heading_shows pending_link_and_connect pending_login_link_is_private a_pending_share_does_not session_loss_drops
```

The layout test opens nine destinations in each bundled language at 760 × 520 logical points. It checks the bottom edge of **Ignore link** and scans accessibility labels and values for private test strings. During browser sign-in it opens help, invokes **Copy**, closes help and dismisses the pending link. The only clipboard command must contain the redirect URI. Session tests cover a delayed short-link response and a track lookup interrupted by sign-out. Repeat with a real browser and two accounts before tagging.

The compact sign-in test covers all 17 languages at six zoom levels from 100% to 250%. The bottom of the scroll area is the last usable row. A link can fit inside the window and still be clipped by the card. In a fresh profile, open a playlist link at 760 × 520 and 250% zoom. Both **Ignore link** and **Connect Spotify** should be visible before scrolling. Dismissing the link should leave the sign-in action available.

For a running signed-out player, expand Proxy Settings and scroll down to Apply settings without applying changes. Forward a playlist, replace it with an artist and repeat the same artist URI. Each delivery should bring the prompt into view once. Scroll back down and confirm the draft remains. A late click on the previous prompt must leave the new one intact. Repeat while waiting for the browser.

Check sign-in recovery without opening a browser.

```powershell
cargo test --locked --no-default-features --lib -- translated_windows_login_retry zoomed_login escape_leaves_manual closing_manual_registration
```

On Windows, all bundled languages must offer retry after a timeout, refusal or unavailable browser. Retry should reuse the pending registration. **Start over** should forget it. At 304 × 208 logical points, keep the primary action and the manual field in view.

For the packaged check, use a test profile and an empty clipboard. Open manual setup, type a partial value and wait a moment. Press Escape, reopen the field and press Ctrl+Z. The field must stay empty. Repeat with **Back**. A partial value must never start sign-in or replace a saved registration.

Check the Windows setup assistant and the manual fallback.

```powershell
cargo test --locked --no-default-features --lib -- saved_button_is_available manual_setup_translates rejected_registration
cargo test --locked --no-default-features --test localization
```

The guide test checks the primary action in both themes for all 17 languages. It covers the save prompt at 4K and 100% to 250% zoom, then checks the other states at the minimum window size and maximum zoom. It injects a stale reply after retry. The manual checks cover the Client Secret warning, both helper controls and the last consent instruction at 760 × 520. A rejected registration should offer import immediately when the field is empty. The imported draft should require a separate sign-in click. These tests run without a browser. Repeat the packaged check with the actual browser and review the translations in context.

Install the setup test prerequisites above and `pywin32`. Test only a trusted local build. The check runs the installer in payload verification mode and launches the player from the selected directory and ZIP. Use the same checkout that produced the candidate.

```powershell
python packaging/windows/test-spotirust-first-run.py --dist "dist/candidate"
```

Omit `--dist` to use the repository's `dist` directory. Before launching any candidate executable, the test verifies all three SHA-256 entries and [checks the full license bundle](../CONTRIBUTING.md#third-party-notices). It compares the ZIP contents with the executable and source notices and checks `--version` and `--help` against the Cargo package and product name. Matching hashes detect mixed or damaged files. They cannot establish who built the package.

The test opens the extracted ZIP in Russian and a staged Inno installation in English on private Windows desktops. Both copies must contain the same executable, license and notices. The shipping installer must report matching hashes for its four embedded files and exit before installation. The staged installer omits shell integration and shortcuts. Each copy gets a temporary portable marker and empty data directory to prevent profile migration. The shipping ZIP does not include that marker.

A playlist URI should bring up sign-in even with `--start-hidden`. Restarting without arguments must clear the pending link. Separate processes then forward the same HTTPS playlist twice, an artist URI, a localized album URL, a Cyrillic search with a space and the Liked Songs URI. The test checks that playback stays stopped and dismisses each prompt through Windows UI Automation. A malformed URI must leave the pending prompt visible. An unrelated website must leave it dismissed.

After each copy exits, an isolated receiver checks the commands emitted by that same executable. Each valid link must produce exactly one navigation command. Invalid URLs must produce none. This also covers short links without sending them to Spotify.

The test never invokes sign-in. It checks the prompt, not the destination after login. A private desktop can lack an Explorer tray, so this test does not verify the tray icon, default apps, browser routing or a real account.

For a comparable performance run, set `SPOTIRUST_QA_MEASURE=1` for the test process. This replaces the mixed inputs with 20 identical HTTPS playlist handoffs and dismissals. Before and after the loop, it waits two seconds and measures CPU over five idle seconds as a percentage of one logical processor. The snapshots separate total working set, private working set and private commit. Older Windows versions may report the private working set as unavailable. Launch timings include UI Automation discovery with 250 ms polling. Each cycle logs the secondary process lifetime, the elapsed time until the pending action is detected and the separate duration of the automation call. The last number includes Windows accessibility overhead and cannot establish mouse input latency.

## Sign-in layout

These tests run without a desktop window or a Spotify account. Run them from the repository root.

```powershell
cargo test --locked --no-default-features --lib ui::login::layout::tests
cargo test --locked --no-default-features --lib logo_reuses_the_current_density
cargo test --locked --no-default-features --lib zoomed_login_keeps
cargo test --locked --no-default-features --lib switching_intro_and_connected_library
cargo test --locked --no-default-features --lib the_sign_in_card_fits
cargo test --locked --no-default-features --lib first_login_copies_only_redirect
cargo test --locked --no-default-features --lib cancelling_the_guide
cargo test --locked --no-default-features --lib -- escape_cancels_a_ready_import escape_leaves_manual_setup
cargo test --locked --no-default-features --lib saved_button_is_available
```

Check the startup screen at maximum zoom in the smallest window. The glow and status line should both fit. Move the window between monitors with different scaling. The logo should stay sharp. The texture test checks that egui releases the previous raster and skips uploads on unchanged frames.

The geometry test covers 760×520, 1280×800 and 3840×2160 at 50–250% zoom in ten percentage point steps. The accessibility test uses the smallest logical viewport, 304×208 points. In English and Russian, the main button and manual input must be visible before scrolling. The instructions below them may scroll vertically. Escape should cancel the browser authorization wait without saving a registration.

On Windows, try **Esc** while the assistant waits for the form and again while it waits for Save. Retry, choose **Set up manually** during the wait and check that the input gets focus immediately. Returning to the browser must not replace text entered in that field. Repeat with reduced motion and verify that the startup logo stays still.

The **Saved, sign in** test checks the button bounds in both themes and languages at 3840×2160 and at 760×520 with 100–250% zoom. It activates the button at maximum zoom and delivers the two results out of order. Only the current attempt may start authorization. Run the following test to simulate two consecutive missed tabs and cancellation. The assistant must keep checking for a saved app without requesting a form fill.

```powershell
cargo test --locked --no-default-features --lib missing_the_saved_tab_keeps_guided_retries_read_only
```

## Browser assistant

The browser and renderer runners require x64 Python 3.10+ and pywin32. They create a private desktop for each run and leave the visible desktop active.

Run `python packaging/windows/test-spotirust-browser.py` with Playwright for Python, Chrome and Edge installed. The runner creates temporary profiles and serves a synthetic form in memory. Leave the browsers' accessibility flags at their defaults so the first run exercises delayed document discovery.

In both browsers the runner checks empty and prefilled fields, conflicting redirects, ambiguous fields, a saved registration URL and an unrelated origin. The required-field case uses the dashboard's `(required)` labels and **Add redirect URI** button without a product picker. The agreement and Save controls must remain untouched.

Edge can report a successful edit while the accessibility value is still empty. Keep the 15-second attempt deadline across discovery, editing and readback. Only poll the selected controls while the same document remains active. A different redirect, a failed read or a cancelled attempt must stop the check without repeating a write.

Run `cargo test --locked --no-default-features --lib ui::login::autofill` for deterministic tests of late confirmation, timeout, cancellation and conflicting values. The timed tests use a simulated clock.

Three more cases cover the wait after autofill. Updating the URL and page content together must import the fixture ID. Navigating away must end the wait with an empty draft. For an address-only change, Chromium may delay the accessibility update. The assistant must either import the exact ID or stop with an empty draft when focus leaves the test window.

The runner supplies a test window handle and simulates focus loss. Verify live sign-in, tab switching and the current Spotify form separately. Try **Saved, sign in** immediately after saving. Only one authorization page should open, even if the automatic check finishes at the same time.

## Artist pages under rate limits

Run these checks without a Spotify account. The transport tests use a local HTTP server. The demo keeps the network backend offline and simulates a delayed profile in the UI.

```powershell
cargo test --locked --no-default-features --lib -- artist_ popular_tracks api::client::tests:: failed_collections
cargo run --locked --no-default-features --features demo --bin spotifast -- --demo --demo-page artist:art0 --demo-show artist-limited --demo-size 1160x800 --demo-language ru
```

- A 429 pauses requests on the affected authorization. Check that the first reads after the deadline start separately and that waiting readers leave network capacity for playback controls. Writes still respect the server deadline.
- With a missing profile, check that available tracks and albums open. A direct artist link can use a matching credit when the library has no preview. Resizing the window must keep the retry control in view.
- The visible page gets one automatic profile retry after the pause. Navigate away before the deadline and check that the hidden page sends no retry. A later deadline can defer an unsent attempt. An exhausted quota has no automatic retry.
- Disconnect and reconnect after a failed first album page. A failed continuation must keep the releases already on screen.

Use a signed-in session to check real catalog availability separately. Do not generate traffic to trigger a live rate limit.

## Artist discography and card navigation

```powershell
cargo test --locked --no-default-features --lib -- artist_overview artist_catalog discography card_ids_stay_stable catalog_quota
cargo run --locked --no-default-features --features demo --bin spotifast -- --demo --demo-page artist:art0 --demo-show artist-editions --demo-size 1240x1500 --demo-language ru
```

The sample catalog contains two editions of **Echo** and a repeated copy of the first release. Expect two cards with different years. Click each title and check that the corresponding album opens. Only the first album has a complete offline detail page. Move the pointer directly from the first Play overlay to the next title and click while the overlay fades.

The transport test counts requests on a loopback server and checks account isolation, stale expiry and release of the response after three seconds of inactivity. Only the most recently requested artist can reuse a completed overview. The stored response has no credentials. Switching accounts or clearing the authorization drops it.

Exercise the first catalog read with and without a ready playback session. A failure before or after a new session connects should trigger one fresh attempt on the visible tab. An old reply must never replace a newer catalog. Retrying a failed continuation should keep the existing preview visible.

On a signed-in account compare the first ten popular releases to Spotify Desktop separately. The expanded catalog uses its own ordering. A missing ranking should show **All** without promoting a recent release to the top of a fabricated ranking.

## Panel layout and animation

At a 760 × 520 window size and 250% app zoom, the content area has at most 304 × 208 logical points. Press Ctrl+B, scroll past the library filters and open a playlist. Check that the selected page appears. Open Queue, Friends, Lyrics and Now Playing one at a time. Each panel should use the page width when it cannot fit beside the page. In a very short window, check that the track, transport and remote-device warning stay visible. Escape should dismiss the panel and restore the seek and volume controls. Focus Search and check that results are visible. Restore the original zoom and verify that the desktop panel widths and library preference are unchanged.

At that size, use `--demo-show lyrics` to check that the active line sits below the controls. Click a timed line, scroll by hand and select **Follow**. Resize from tall to medium to short while following the same line. It should stay visible without waiting for the next timestamp. Compare both themes. With `--demo-show now-credits`, look for the small cover beside the song title. Open the album from the cover, return and scroll to the credits. A tall window should bring back the full-width artwork.

In both the lyrics panel and full-screen lyrics, press a timed line and release on the same line. Check that the player seeks to its start. Repeat while changing the song or playback device between press and release. Neither change should trigger a seek or resume following. Offline tests also cover timing corrections, mismatched lyrics, timestamps beyond the song and unsynced text.

With Search focused at the same zoom, press Ctrl+B. Focus should move to the library toggle. Escape should return to Search without changing the query. Repeat with Ctrl+Shift+Q and check that focus moves to the selected Queue or Recent tab. Shrink the window until the tabs scroll with the songs, then enlarge it. Press Enter to activate the focused tab. Check both the side panel and the queue beside full-screen lyrics.

For the Recent tab, compare `--demo-show recents`, `--demo-show recents-empty` and `--demo-show recents-error`. The first view should show sample history. At 760 × 520 and 250% zoom, check that the empty view explains where plays will appear and that a network failure leaves Retry visible above the player. Repeat at 1024 × 700 and 200% zoom in the light theme. Scroll the Queue, switch to Recent and then return. Each tab should keep its own position in the side panel and in fullscreen. If the next history page fails, the existing tracks should stay visible. Retry should appear below them and request one page only when clicked. A repeated or newer timestamp must stop pagination without losing new rows.

```powershell
cargo test --locked --no-default-features --features demo-memory --lib -- compact_panel panel_minimum short_library_scroll short_window queue_header_keeps_keyboard_focus recents_ queue_tabs_
```

The following filters exercise the library, window geometry and accessibility tree without a native window. They use sample data. Run them from the repository root.

The ordering tests include a library with 2,048 artists and 2,048 saved albums. Before painting, rows should borrow their sort keys and hold no owned text or image URLs. After painting four selected rows, only those four should have navigation targets. The filtered album and podcast test checks that pinned entries still point to the correct library items after sorting.

```powershell
cargo test --locked --no-default-features --lib sidebar::shifts
cargo test --locked --no-default-features --features demo-memory --lib sidebar::ordering_tests
cargo test --locked --no-default-features --lib automatic_now_playing_yields
cargo test --locked --no-default-features --lib panel_choices_survive
cargo test --locked --no-default-features --lib -- library_rail_keeps_focus now_playing_rail_resets
cargo test --locked --no-default-features --lib -- now_playing_slide_keeps ui::now_playing::tests::entry_
cargo test --locked --no-default-features --lib a_focused_text_field_keeps
cargo test --locked --no-default-features --lib narrow_library_ellipsizes
cargo test --locked --no-default-features --lib translated_sidebar_keeps
cargo test --locked --no-default-features --lib topbar_controls_fit_at_high_zoom
cargo test --locked --no-default-features --lib compact_search_switches
cargo test --locked --no-default-features --lib side_panels_reserve_the_page
cargo test --locked --no-default-features --lib player_bar_keeps_controls_separate
cargo test --locked --no-default-features --lib player_bar_picker_keeps_done_reachable
cargo test --locked --no-default-features --lib player_bar_drops_stale_slider_gestures
cargo test --locked --no-default-features --lib -- thin_slider_ mini_seek_
cargo test --locked --no-default-features --lib playing_episode_menus_stay_bound
cargo test --locked --no-default-features --lib short_window_keeps_content
cargo test --locked --no-default-features --lib now_playing_preview_only_seeks
cargo test --locked --no-default-features --lib lyrics_keep_contrast
cargo test --locked --no-default-features --lib long_hero_titles
cargo test --locked --no-default-features --lib narrow_search_
cargo test --locked --no-default-features --lib -- loading_home_shelves home_filters_fit
cargo test --locked --no-default-features --lib narrow_settings_
cargo test --locked --no-default-features --lib settings_exclude_unavailable_milkdrop
cargo test --locked --no-default-features --lib a_shift_shortcut
cargo test --locked --no-default-features --lib each_half_of_a_search
cargo test --locked --no-default-features --lib demo::tests::palette_
```

The header test checks widths from 304 to 3840 logical points at two heights, with an empty field and a long query. It compares the bounds of buttons and the input in the same accessibility update. The compact search test types Cyrillic text into an 80-point field, clears it and activates Browse.

The player bar test checks 14 widths in English and Russian in both themes. It uses a paused track with long metadata and a simulated device name. The short window test renders the header, player and Connect footer together. The lyrics test clicks synthetic lines and inspects the queued actions without sending them to any device.

The playlist picker test opens a liked song's checklist at 304 × 208 logical points, resizes the window to 1280 × 800 and returns to a compact layout. It checks the filter, Liked Songs and Done bounds. English uses AccessKit actions and Russian uses simulated pointer clicks at the centre of each target. Stop playback before confirming, then restore the same song. The old selection must be gone. A switch to a podcast must also discard those changes, and Save episode must target the new episode. The separate episode menu test checks both the bottom bar and Now Playing. These tests run offline and do not cover a physical display transition or a screen reader.

The slider test starts a drag at 304 × 208 logical points and switches either the track or the target device before releasing. The new destination must ignore both the release and a late AccessKit increment. A fresh click must work. During a track change on the same device, the volume drag must continue. A separate test checks that a secondary click does not start a preview. The seek control also shows elapsed and total time when focused without a pointer and responds to the right arrow. The mini player also ignores old seek gestures after track and device changes. These checks inspect UI actions in an offline fixture.

Hold a slider at 75% and triple its width without moving the pointer. The release should keep 75%. A new click at the same coordinate should now select 25% if the left edge stayed fixed. If the bar disappears for the release, it should return without an active preview or a new playback command.

The contrast test measures both active and upcoming lines on the default palettes. It checks a minimum ratio of 4.5 against five artwork tints and the background used when artwork is missing. Custom themes need their own checks.

In the demo, open Search at 760 × 520. The first song should fit below the top result. Hover the card and click a long artist name. The link should stay clear of Play as the layout changes between one and two columns.

Use `--demo-show home-loading` in a tall window to check Made for you, New releases, Recently played and Top artists. Each shelf should reserve space for its cards and expose one loading label to screen readers.

For artwork selection, run the focused cases with demo fixtures enabled.

```powershell
cargo test --locked --no-default-features --features demo-memory --lib -- missing_image_urls playlist_with_a_blank library_uses_the_square grid_cards_use_smaller image_picker playlist_banner_needs quick_access_tiles compact_home_keeps
```

A missing, null or whitespace-only address must not win on dimensions. An episode without usable art should display its show cover. Check a playlist with a small square cover and a large landscape banner. The library should keep the square image in both views and avoid a second copy of the same URL. Open the playlist to check its wide header.

The compact Home test checks that the German Liked Songs label fits on one line without truncation at panel widths of 624, 660 and 1100 logical points. On hover, the Play button retains its own space.

The search tests cover long history entries, translated categories, filters with no matches and the artist link inside the top result. The split search test delivers playlist and catalogue replies in both orders and checks that the original playlist buffer survives. The settings test checks the page and its accessibility bounds at seven widths from 240 to 3840 logical points in all 17 languages and both themes, with a long account history path. It uses a tall canvas to include controls below the fold.

For a visual check, use a paused interactive demo in an isolated Windows test profile with a notification area. The automated renderer probe disables the tray icon. Repeat in English and Russian at normal and increased display scale.

1. Start with a wide window and automatic Now Playing. Drag the window edge inward until the right panel disappears, then widen it again. The saved library and queue widths should return.
2. Open the queue and switch to Now Playing with Ctrl+K. An explicitly opened panel reserves room at the minimum window width. Collapse the library to its 72-point rail and verify that the minimum falls. Restore the window from the tray and check both panel choices.
3. Pin a playlist with a long title. At the narrowest library width, check the title and owner against the pin and playback indicators. Verify the full title with a screen reader. Repeat in compact mode and check Home tiles while their play buttons fade in.
4. Drag a library row across several neighbours, reverse direction and cancel. Check that the rows settle and idle redraws stop. With reduced motion enabled, the gap should move immediately.
5. Hide the library and increase zoom. Check the caption buttons, drag the empty title bar and tab to Browse. Narrow windows put search below the caption when there is room. At minimum height the header stays on one row and the top-left menu holds Back, Forward and the library toggle. Below 420 logical points, check Listening activity and New releases in the same menu.
6. With the library expanded, resize through 990 logical points in both directions. Automatic Now Playing should yield below this width. Repeat with the queue pinned and check that changing the header layout leaves the centre column's width reservation unchanged.
7. Resize across 710 logical points. The player should switch between one centred transport group and two rows without growing taller. At the smallest width, hover over the cover for the track name and over the seek bar for elapsed time and duration. Verify that changing the width does not open the device picker or change playback.
8. Use the light and dark themes with Now Playing at its narrowest width. Check the contrast of active and upcoming lyrics, the artist card, credits and queue labels. Verify that the Show button and individual lines have separate click targets.
9. Open an artist, an album and a playlist with long names. Resize the centre column from 1280 to 240 logical points. Check that the title stays inside the header, takes at most two lines and shows the full name in a single tooltip when shortened. Verify the full name with a screen reader.
10. In Search, hover over a long recent query and remove it. Select a category, open a song's artist link and verify that playback stays paused. Check that empty filters show a message after loading finishes.
11. Resize Settings with the theme picker and equalizer visible. Verify that every band remains reachable and the preset name and Save button wrap separately. In a build without MilkDrop, check that its controls and shortcuts are absent. Ctrl+K should still open the command palette.
12. Open Ctrl+K above full-screen lyrics. Escape should dismiss only the palette. Reopen it and hold Down, then paste a playlist link. The first result should stay visible. Click outside to dismiss it and confirm that Ctrl+K starts with an empty query.

The palette checks use the egui accessibility tree and synthetic input at five sizes, from 304×208 to 3840×2160 logical points. The size checks cover English and Russian in both default themes. The separate `pasted_link_labels_follow_the_active_language_in_search_and_the_palette` test switches through all 17 languages. It checks the multiple-link hint in Search and the playback, cache and link actions in Ctrl+K, then opens the original mixed-case playlist ID. The offline renderer probe below measures the top-left menu separately. It does not open the command palette.

## Menu and idle redraws

These headless tests use generated input and a paused demo. They do not move the Windows pointer or require a Spotify account.

The application menu tests check labels in all 17 languages. In a 304 × 208 viewport, **End** scrolls the last item into view. Moving back up and toggling local playback leaves the check mark set on reopening. Another test changes the memory reading from 99 to 100 MiB while the cache row has focus. Pressing **Down** and **Enter** should open the command palette and keep the current page until a second **Enter**.

In the command palette, select a playlist, reorder the library and press Enter. The same playlist should open. If the playlist disappears while selected, Enter must wait for another choice. Releasing a held click on the replacement or invoking the previous accessibility action must do nothing. A fresh click should still open the result. Closing the palette must also remove the query editor and its undo history.

```powershell
cargo test --locked --no-default-features --lib ui::app_menu::tests
cargo test --locked --no-default-features --lib ui::card_menu::tests
cargo test --locked --no-default-features --lib artist_view::tests
cargo test --locked --no-default-features --lib relative_date::tests
cargo test --locked --no-default-features --lib -- application_menu_ ellipsis_menu_stays_open palette_tracks palette_discards
cargo test --locked --no-default-features --features demo-memory --lib menu_probe_records_two_visible_outputs
```

Fastframe can request an extra layout pass to measure the icon column. The application should draw the page once per click, including when egui allows only one pass. Check both the first and repeat opening with the [renderer probe](#read-the-results) before drawing conclusions about native latency.

Browse 1,000 different cards without activating them and check that closed context menus do not accumulate. A right-click or Shift+F10 should open the menu for the selected item. Reordering the shelf should preserve ownership. Removing the item should close the menu.

On a wide artist page, repeated frames should reuse the liked count. A library append should scan only new rows. In a paused playlist, a visible relative date should request a redraw at the next change of its label. Other controls and playback checks can independently request an earlier frame.

## Navigation and cache lifetime

Run `cargo test --locked --no-default-features --lib grant_removal_failure` to simulate a blocked sign-out marker and check that one warning survives the account reset.

Run `cargo test --locked --no-default-features --lib linked_cache` in a temporary test environment where symbolic link creation is allowed. The directory tests return early on Windows when the current account lacks that permission. The hard link case runs independently. Fixtures include files outside the cache and assert that clearing, sign-out and partial playlist writes leave them intact.

These focused tests use synthetic data. They do not require a Spotify sign-in, a native window or audio playback.

```powershell
cargo test --locked --no-default-features --lib page_scroll::tests
cargo test --locked --no-default-features --lib page_switches_reuse_two_areas
cargo test --locked --no-default-features --lib settings_scroll_survives
cargo test --locked --no-default-features --lib app::eviction::tests
cargo test --locked --no-default-features --lib -- evicted_playlist_restores linked_album_row
cargo test --locked --no-default-features --lib tray_sweeps_keep
cargo test --locked --no-default-features --lib late_metadata_respects
cargo test --locked --no-default-features --lib closing_releases_the_play_count_table
cargo test --locked --no-default-features --lib metadata_eviction_preserves
cargo test --locked --no-default-features --lib reset_data_drops_track_requests
cargo test --locked --no-default-features --lib reset_data_keeps_local_plays
```

The central panel reuses two egui scroll areas. Page changes reset the incoming area's gesture state. The app keeps offsets for the last 60 distinct pages. A loading placeholder has its own temporary offset. The tests count retained states and check restoration after navigation and window recreation. Use the process counters below to measure actual memory use.

The track cache targets 800 entries with a window and 128 in the tray. Check after a sweep because late responses can temporarily increase the count. The smaller budget applies until the window returns. A sweep also reduces each page cache to two entries where possible. Active playback, pending edits and protected requests can keep extra pages alive.

The offline tests draw the central panel with synthetic data. One saves a position near row 720 of a 1,000-track playlist, removes the page and simulates a failed first request. After recreating the egui context and returning only the first 50 tracks, the panel must restore the offset and request the distant rows. Another test starts with a saved position near row 150 in an album. A link to row 12 must survive a failed request and bring that song into view on retry.

For a manual check, scroll down a long playlist, visit enough other playlists to evict the original, then return with Back. Check the first visible row after loading, including when only the first batch of tracks is available. Repeat after restoring the window from the tray and after an offline retry. Finally, leave a long album near its end and open a link to one of its first songs. The explicit link should take priority over the saved position.

Artist and album metadata share a separate budget of 48 pages while open and six in the background. The client checks this budget on each reply, including requests sent before closing. The current page and pending refreshes are protected. One test delivers 64 replies after closing and checks that shared counts survive. Another evicts a synthetic 4,096-track album and checks the capacity of the play count table. A smaller table does not guarantee an immediate drop in resident memory.

## Desktop artwork

These tests exercise the loader and media control integration without playback. They use synthetic files and a headless egui context.

```powershell
cargo test --locked --no-default-features --lib images::media_file::tests
cargo test --locked --no-default-features --lib images::tests::media_file_
cargo test --locked --no-default-features --lib artwork_maintenance_does_not_wait
cargo test --locked --no-default-features --lib the_media_controls_only_hear
```

Repeated frames should start one background file check per cover. A late reply must never replace a newer cover or restore a cleared path. The file writer wakes the current window after the final rename. A metered connection still allows cached files.

The retention test completes 16 synthetic downloads of 128 KiB each. The loader should retain zero encoded bytes for media controls alone. If a visible row and an upcoming row each join a different download, it should retain 256 KiB until the window closes. These counters exclude in-flight writes, graphics allocations and other process memory. Measure the Windows working set separately.

## Cover lifetime during navigation

These headless checks use artificial images, the egui texture manager and the renderer allocation estimates. They do not open a window or measure GPU memory.

```powershell
cargo test --locked --no-default-features --lib rapid_scroll_reclaims
cargo test --locked --no-default-features --lib scrolling_frees_egui
cargo test --locked --no-default-features --lib resizing_
cargo test --locked --no-default-features --lib revisiting_pages
cargo test --locked --no-default-features --lib preview_lifetime
cargo test --locked --no-default-features --lib playlist_cover_preview_survives
```

- Scroll through 640 simulated Direct3D thumbnails. The cache should retain the newest 160, including all 40 visible rows. A separate test checks the actual texture IDs egui releases.
- Resize one cover through 32 sizes. Keep both sizes painted in the last frame and evict older ones under pressure. When a 64-pixel source is drawn at 96 pixels, larger requests should reuse its texture. A 32-pixel thumbnail should still get a smaller copy.
- Alternate two pages 40 times. Both textures should keep their IDs until eviction. On return, a retired cover should reload from disk.
- Replace a playlist draft and close the editor. Its JPEG should remain registered only while another draft or pending upload uses it. Clearing the artwork cache should restore a current selection.

## Page errors and queue tabs

Use a demo build with `--demo-page artist:art0 --demo-show playing-next,artist-error --demo-language ru --demo-size 980x720`. The fixture simulates a failed connection. Retry should fit below the full message, leaving the known artist, songs and albums accessible. At 1180×800 the same button should fit beside the message. Switch to `artist-limited` to see the automatic retry notice. These fixtures do not make a rate-limited Spotify request.

Confirm that the trailing edge of Recent stays readable next to Save and Close. Click the last letter in the sidebar and in the fullscreen lyrics column, then switch back to Queue. Test both languages and both themes. Save should include the current item followed by each unique queue URI in playback order. Drawing the header should never construct the playlist.

### Playlist creation during navigation

The default test suite exercises playlist creation using simulated replies. Run the dismissal and retry cases together with the existing duplicate-prompt test.

```powershell
cargo test --locked --no-default-features --lib -- submitted_playlist failed_playlist_creation a_duplicate_question_waits
```

1. Submit tracks A and B. Close the dialog before Spotify replies and open another draft containing C. On success only A and B should be sent to the first playlist. Keep the new draft and the current page open.
2. Submit the same selection again. A repeated reply from the first request must leave the second request pending. After an account reset neither reply may add tracks or update the library.
3. Return a rate limit error while the original dialog is still open. Keep the draft available for retry. A duplicate-track prompt waiting behind the dialog should appear after successful creation.

On a test account, also check the server-side result after the add-items request completes. Creating the playlist and adding its tracks are separate operations. Closing a dialog is different from exiting the process between those operations.

## Graphics and memory

On Windows, builds without MilkDrop first try a hardware Direct3D 12 adapter that supports the window. If the driver list has no compatible hardware, Spotirust tries a compatible software adapter such as Windows WARP. If initialization returns an error before the app takes ownership of the window, Spotirust retries with OpenGL and remembers that fallback until exit. A renderer failure after startup does not launch a second copy of the app. MilkDrop builds use OpenGL.

The renderer belongs to the window. Closing to the tray drops its device and surface while the background app continues to run. Windows and the driver can release memory several seconds later. The app does not force the working set out of RAM. Compare the long background pauses separately from rapid close and reopen cycles. The active Direct3D window can use more memory than OpenGL, especially during repeated window creation.

The [Windows application manifest](../packaging/windows/spotirust.manifest) requests [Segment Heap](https://learn.microsoft.com/en-us/windows/win32/sbscs/application-manifests#heaptype) on supported Windows versions. It helps Windows release unused heap pages after window teardown. The runner reports the preference embedded in the binary. Actual support depends on the OS. The graphics allocation policy is independent of this preference.

### Reproduce a session

Build with the optional demo feature. Give each run a new output directory. The regular packaging script rebuilds without the demo feature.

```powershell
cargo build --release --no-default-features --locked --features demo --bin spotifast
python packaging/windows/test-spotirust-runtime.py target/release/spotifast.exe target/probe-1280 1280x800
```

The renderer test uses a paused sample library and may download placeholder artwork. It opens the top-left menu twice with Escape between clicks, visits five pages and recreates the native window through the shell's background mode. It repeats this sequence 12 times by default. Each window must produce at least 60 visible menu frames across the two openings. The probe disables account restoration, media controls, the tray icon and startup registration. It tests the window lifecycle independently of the notification area.

For memory analysis, build the optional instrumented binary. Use the same binary and artwork for the native and headless controls. The instrumented allocator adds overhead, so use the ordinary demo build for timing comparisons.

```powershell
cargo build --release --no-default-features --locked --features demo-memory --bin spotifast
$probe = "packaging/windows/test-spotirust-runtime.py"
$exe = "target/release/spotifast.exe"
python $probe $exe target/probe-cold 1280x800 --cycles 36
python $probe $exe target/home-dx 1280x800 --home --rest-seconds 10 --require-dx12 --require-gpu-release --warm-from target/probe-cold
python $probe $exe target/home-gl 1280x800 --home --rest-seconds 10 --no-dx12 --warm-from target/probe-cold
python $probe $exe target/home-ui 1280x800 --home --rest-seconds 10 --headless --warm-from target/probe-cold
python $probe $exe target/photo-seed 1500x900 --playlist banner --rest-seconds 12
python $probe $exe target/playlist-square 1500x900 --playlist square --rest-seconds 8 --require-dx12 --require-gpu-release --warm-from target/photo-seed
python $probe $exe target/playlist-photo 1500x900 --playlist banner --rest-seconds 8 --require-dx12 --require-gpu-release --warm-from target/photo-seed
python $probe $exe target/probe-warm 1280x800 --cycles 36 --warm-from target/probe-cold
python $probe $exe target/probe-rest 1280x800 --cycles 5 --rest-seconds 10 --warm-from target/probe-cold
python $probe $exe target/probe-baseline 1280x800 --cycles 36 --warm-from target/probe-cold --default-pools
python $probe $exe target/probe-control 1280x800 --headless --warm-from target/probe-cold
python $probe $exe target/probe-dx12 3840x2160 --require-dx12 --warm-from target/probe-cold
python $probe $exe target/probe-fallback 1280x800 --cycles 2 --rest-seconds 3 --no-dx12 --require-wgl-release --warm-from target/probe-cold
python $probe $exe target/probe-tiny 1280x800 --cycles 2 --rest-seconds 3 --no-dx12 --require-wgl-release --warm-from target/probe-fallback --tiny-artwork
python $probe $exe target/probe-resize --resize --cycles 4 --require-dx12 --warm-from target/probe-dx12
```

On a WGL system, `--require-wgl-release` checks the [current context on the window thread](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-wglgetcurrentcontext) at startup and after closing. It also checks for surviving strong references to the glow context. Omit this flag when comparing older binaries or testing a different OpenGL implementation. Use the GPU counters separately to measure residency.

Use `--tiny-artwork` with a complete warm demo profile. It writes one-pixel images under the original cache keys in a fresh output directory and rejects unexpected full images. Check that the normal and control runs visited the same pages and had no pending artwork. Repeat both in new processes before attributing a difference to cover size.

`--home` opens Home with a paused queue for one window lifetime. It skips menu input and page changes. Use a fresh output directory for each repeat. Read the idle, hidden and settled rows in `cycles.csv`. This control produces no menu timings. It cannot be combined with `--cycles` or `--resize`.

### Compare two Home builds

Build each revision with `cargo build --locked --release --no-default-features --features demo-memory --bin spotifast`. Save each executable under a different name. Use only trusted local demo builds. The script runs both executables on a private Windows desktop. Use an earlier completed demo run with a populated artwork cache for `--warm-from`.

```powershell
python packaging/windows/compare-spotirust-home.py target/before.exe target/after.exe target/paired-home --warm-from target/probe-cold --pairs 4 --rest-seconds 6
```

Use a new output directory for each comparison. Add `--size 3840x2160` for 4K. The script reverses launch order after each pair and requires the same adapter, client dimensions and scaled artwork byte count. Both builds must release dedicated and shared GPU memory after the window closes.

Read `comparison.csv` for each run and the console for medians. Compare `private_ws_MiB` for private resident RAM, `private_MiB` for private commit and `rust_bytes` for live allocations tracked by the Rust allocator. The settled phase includes a further 16 seconds after the hidden phase. Check per-run logs and the range of values before attributing a small change to the patch.


`--warm-from` copies only cached artwork from another demo run. Each run starts a fresh process. The headless control draws the same egui views without opening a native window. It bypasses the native shell and presentation, so the difference covers more than the graphics driver. On a PC with Direct3D 12 hardware, `--require-dx12` checks the selected renderer in every window. The separate `--no-dx12` test rejects adapters in the demo selector and checks that fallback happens exactly once. It still runs adapter detection, which can affect early samples.

### Verify the artwork budget on Direct3D 12

The artwork cache targets 20 MiB of encoded images and GPU copies. A visible screen can exceed that target. The last painted covers stay resident across idle pauses. Eviction removes older, offscreen covers first.

The current egui-wgpu renderer uploads a single RGBA8 level. The Direct3D 12 backend places each texture and its bind group's sampler index buffer in separate allocations. The estimate rounds each resource to [default D3D12 placement alignment](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_resource_desc#remarks). OpenGL uses the mipmapped image estimate. Recheck both assumptions after a renderer upgrade.

On a Windows system with a hardware Direct3D 12 adapter and allocator reports, run the offline GPU test.

```powershell
cargo test --locked --no-default-features --features demo-memory --test dx12_artwork -- --ignored --nocapture
```

The test uploads 640 synthetic 32×32 images through egui, evicts offscreen artwork and drops the remaining images. It reports live allocator bytes at each step. Subtract the final reading from the full and trimmed readings to isolate the cover allocations. The initial reading may include pending renderer uploads. The test does not open a window or contact Spotify.

### Separate memory growth from delayed reclamation

Use the same artwork, adapter and executable for a short and a long pause. The default pause is two seconds. `--rest-seconds` accepts 2 through 60 and applies both to the open window after navigation and to the background interval after close. The first and last cycles still include 16 additional seconds in the background. Give the run enough time to finish.

Compare active Rust allocations, heap commit, private resident pages and process commit across cycles. If the working set rises, check whether it stays high in the final background interval. Repeat with `--headless` to remove native windows and GPU work. A stable Rust counter alone cannot rule out memory retained by native libraries.

The `opening` phase starts with a request for the next window. Separating this interval keeps initialization CPU time out of the previous background sample. For timing comparisons, run benchmarks sequentially after compilation finishes. Exclude the first window when comparing restore times.

### Check resize behavior

For a fixed 4K run, use `python $probe $exe target/fixed-4k 3840x2160 --require-size --cycles 3 --rest-seconds 3 --require-dx12 --require-gpu-release`. The last three idle samples of each window must all match the requested client dimensions reported by Windows. The check rejects an absent or unstable window and requires an explicit integer size. Use this separately from interactive resizing or headless tests.

Omit the size argument when using `--resize`. A fixed capture pins both window limits. During each pause, the resize test requests the minimum size, tries 1920×1080 and 3840×2160 within the Windows tracking limits, then returns to the observed minimum and the original size. The sidebar and right panel can raise the minimum width. Check the actual dimensions in `process.csv`.

The runner confirms each step before sending the next one. These samples appear as `resize` in `cycles.csv`. The app still logs this period as `idle` in the raw timeline. Exclude resize sessions from idle usage comparisons. A successful sequence verifies size changes and window recreation. Check visual continuity and pointer response separately.

### Compare allocation policies

Use the same instrumented executable, resolution, cycle count and artwork for both runs. Compare `probe-warm` and `probe-baseline` on a machine with hardware Direct3D 12. Verify the selected renderer in both logs. Repeat at 3840×2160 with a cache populated at that size. Record the adapter, driver, scale and any competing system load.

The normal Direct3D configuration sets the initial and maximum suballocation block size to 4 MiB. This keeps short bursts of artwork uploads from growing subsequent blocks. Larger resources can use dedicated allocations. The setting does not cap total graphics memory. The instrumented build accepts `--default-pools` through the Python runner to select wgpu's previous `MemoryUsage` policy and require Direct3D 12.

### Read the results

- `frames.csv` reports times in microseconds. `first_draw_us` ends at the first completed egui frame. The first cycle starts when the probe is initialized. Later cycles start at the request to reopen.
- `first_output_us` and `repeat_output_us` run from the synthetic pointer release to the first egui output containing the visible command row for each opening. An invisible sizing pass cannot end the measurement. OS input delivery, GPU rendering and monitor presentation require separate measurement.
- `open_us` sums UI work across all layout passes of the first frame showing the menu. `draw_p95_us` covers visible menu frames. The interval columns report the 95th percentile and maximum time between consecutive visible frames within each opening. The gap between openings is excluded.
- `idle_draws` counts completed frames after the first second of the visible pause and before the close deadline. Compare it with `rest_seconds` and the CPU counters. Exclude resize tests and headless controls from idle rendering comparisons.
- `allocator.csv` contains live and reserved bytes, block counts and allocation counts after the menu and navigation phases. It is absent when allocator reports are unavailable. Compare these numbers with operating system counters separately. Some resources are outside the allocator.
- `process.csv` records process and GPU counters throughout the run. `private` measures private commit. GPU shared memory has a different meaning from shareable CPU pages.
- `residency.csv` groups resident pages by mapping type and image name. [QueryWorkingSet](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-psapi_working_set_block) identifies pages that can be shared. An image name only accounts for the image mapping itself. Private allocations made by that module can reside elsewhere.
- `cycles.csv` combines medians from the end of each pause with a residency snapshot and end-of-phase cache counts. The first and last cycles include an extra 16-second background interval. The runner checks that encoded covers, estimated texture bytes and table row copies reach zero after window teardown. The `scaled_bytes` estimate depends on the renderer. Compare it with allocator samples and avoid comparing it directly with older builds that counted only image pixels and mipmaps.
- The optional meter tracks live Rust allocation requests and [default Windows heap statistics](https://learn.microsoft.com/en-us/windows/win32/api/heapapi/nf-heapapi-heapsummary). These overlap. Heap commit also includes allocator overhead and unused space. None of these measures should be added to the working set.

For a longer check of page and cache lifetimes in isolation run

```powershell
cargo test --locked --no-default-features --lib offline_navigation_memory_probe -- --ignored --nocapture
```

This test draws 150,000 frames across 50,000 page visits and recreates the egui context 1,000 times. Its working set includes the test runtime and excludes the native renderer.

### Wide window checks

Compare Search, Artist, Settings, Home, Playlist and Album at 1024×700, 1920×1080 and 3840×2160. Search and standard grids use up to 1425 logical points. Home and its section pages use up to 2352 points. Detail pages use up to 1960 points. Settings uses up to 802 points including borders. The side panels keep their own widths.

- Align the first shortcut, section heading and first cover on Home. Click Show all, open a card and go Back twice. Check the original shelf offset and confirm the player stays unchanged. In a narrow column the title remains clickable even if the separate link no longer fits.
- Scroll past the header on Artist, Playlist and Album. The sticky controls should follow the list while the background fills the panel. Try the wheel over the empty space beside the list.
- With a 4K preview, repeat Search, Settings and Home at 125%, 150%, 200% and 250% app zoom. Check that long labels stay clear of playback controls. A native Windows DPI change still requires a separate display test.

### Visual previews on Windows

Run `pwsh -File packaging/windows/prepare-qa.ps1` after changing the Rust UI. Use Python 3.11 or newer with uv. Start the optional local MCP server with `uv run --script packaging/windows/qa_mcp.py` over standard input and output. It does not listen on a network port or ship with the player.

Run `uv run --script packaging/windows/test-spotirust-previews.py` to exercise sixteen preset combinations without opening the player on the active desktop. Pass `--output <new-folder>` to retain the PNG files for visual review. Otherwise the screenshots are discarded. Use `--desktop` for eight additional comparisons covering the personalized Home view, playlist and artist banners, the expanded artist biography, a compact album, Liked Songs, Podcasts and a wide Now Playing panel. Use `--navigation` for eight views covering sign-in, the main menu, Search, both queue layouts, Settings, new releases and saved episodes. Use a separate output directory for each run.

The checks cover tool discovery, PNG decoding, dimensions and blank frames. The navigation run also checks the menu background and labels, selected queue tab and primary buttons in sign-in, new releases and Settings. These checks use the fixed fixture sizes and zoom levels. Two 1380 × 1730 Russian presets also check the rendered content.

- The artist playlist preview checks both photos for single bright lines caused by fractional pixel alignment.
- The library fallback preview checks that three covers are visible and the fourth slot stays empty. Rust tests check ownership and visibility.

The sampling regions depend on the fixture layout. Inspect the images for wrapping and overlap before adjusting the regions for an intentional layout change.

- `preview` renders a fresh demo profile on a private Windows desktop. Choose a screen, English or Russian, window size and theme. Set `zoom_percent` to 100, 125, 150, 200 or 250 to change only the temporary profile. The default capture delay is 1700 ms. Use `delay_ms=5000` to recheck placeholders while a build is running or when capturing at 4K. The menu preset simulates a click inside egui. Playback and device names are sample data. The Windows settings screen reads the current associations.
- Home presets include `personalized-home`, `made-for-you`, `top-mixes`, `recent`, `top-artists`, `top-songs` and `new-releases`. Compare `artist-banner`, `artist-about`, `artist-audience` and `artist-playlists`. Check `liked-by-artist`, `profile`, `profile-empty`, `profile-library`, `profile-following`, `profile-search`, `long-now-playing` and `long-now-playing-wide`. Compare `artist-limited`, `artist-error` and `artist-upcoming` with the normal artist page. For a tall view of track credits, use `1380x1730` with `now-credits`, `now-credits-local` and `now-credits-narrow`. The library also has `albums`, `artists`, `podcasts` and `episodes` presets.
- `installer_preview` renders the final wizard page using Inno Setup 6 and the isolated registration fixture. It supplies the answer to the link prompt, leaves the launch checkbox clear and never opens Settings.
- `link_status` reads the effective Windows handlers for HTTP, HTTPS and Spotify and checks for the saved browser executables. It returns no local paths and launches nothing. An executable on disk does not guarantee a successful launch.
- `verify_handoff` checks the current `dist/Spotirust.exe` against a disposable receiver. Build the Windows package first. This checks navigation after the player receives a URL. It does not change Windows defaults or click a link in Discord.

## Local Windows update rehearsal

Build a trusted candidate with the Windows packaging script. With x64 Python, pywin32, cryptography and Inno Setup installed, run the following command from the repository root.

```powershell
python packaging/windows/test-spotirust-update.py --dist dist/candidate
```

The test generates a one-use Ed25519 key. Only the updater example receives the public half at compile time. The shipping executable keeps the production public key. An offline feed tests rejection of a modified signature, manifest and payload before offering a valid update.

The example stands in for a running Beta 2.1 updater. It starts the real helper and exits. A temporary Inno installer runs the file replacement check and installs the candidate without creating shortcuts or changing Windows associations. A portable marker isolates the new player's data. The test checks the installed executable byte for byte and waits for the real player to acknowledge its first frame on a private desktop. It then checks the window's process against the test job and the installed file. The player must exit normally after a window close request before the test runs the uninstaller. Closing the job alone can leave the executable in use during removal.

The disposable profile starts with six non-default preferences. After the player exits, the test verifies the language, light theme, zoom, library and queue widths, and close behavior. It also checks for a newly serialized setting to distinguish a successful save from an old file left untouched. This fixture has no Spotify session.

This covers the updater protocol. Repeat with a published signature, two installed players and a disposable Windows account before release. Check sign-in persistence and tray exit separately.

## Packaged window measurements

Run the following test before moving a live window between monitors.

```powershell
cargo test --locked --no-default-features --lib changing_native_dpi_keeps_text_and_artwork_on_the_current_display_scale
```

The test keeps one egui context across 11 populated pages, two languages and two themes. Each page visits 100%, 125%, 150%, 200% and 100% again. It checks text scale, requested artwork size, finite clipping rectangles, the active page and the configured library width. These 220 simulated frames do not exercise Windows monitor events, the display driver or presentation latency.

Use the Windows QA Python environment from `qa_mcp.py`. Run
`python packaging/windows/test-spotirust-displays.py --dist <build-directory> --require-mixed-dpi`.
The probe verifies the archive, opens a signed-out window on a private Windows desktop, moves it across the connected monitors and returns it to the first one. It posts pointer messages only to that window. It reports per-window DPI, private resident memory and total working set. The strict mode exits with code 2 if all observed displays have the same DPI. Omit the flag for a same-scale diagnostic. Pass `--visible` on a test desktop to repeat the run with a visible, temporary window. In this mode the probe checks the PID and executable before sending input or closing the window. Run it with Explorer active. The probe requires the test icon to be registered before close and absent after the player exits. It also checks for a tray removal error. A private desktop has no Explorer notification area, so it only runs the window checks.

Only a test process launched with `SPOTIRUST_QA_TIMINGS=1` collects timings. It keeps at most 4,096 samples per window and logs microsecond summaries for each native DPI on close. A change of Windows scale starts a new frame series. The display probe requires at least 30 samples of each metric at every scale it observed, even after moving back to the original display. Displays with the same scale share a summary. `input_to_output` spans egui input processing through the output hook for a drawn frame. `consecutive_input_frames` measures intervals between consecutive drawn frames that both handled input. Neither metric includes a physical input timestamp or display presentation. Use a visible desktop and presentation measurements for those checks.

### Installed player on a clean Windows runner

The [installer workflow](../.github/workflows/installer.yml) runs on the public repository's main branch when the packaging files, version or updater change. It can also be started manually. It builds a fresh release without default features and checks both package payloads. The Windows job has read-only repository access. It does not publish binaries or use a signing key.

The published-handoff job installs Beta 2 on a separate disposable Windows image. It reconstructs the pending download from the published Beta 2.1 installer, checksum list and signature. The installed Beta 2 must validate the download, exit and start its own helper. The job checks the installed file hash, Windows registration, first-frame receipt, one relaunched process and preferences. The old releases exclude software Direct3D, so this job provides two hash-pinned Mesa OpenGL libraries in the temporary installation. It does not use a test key or an account. It tests the historical release pair, not the current candidate.

On a disposable hosted image, the upgrade job installs the published Beta 2.1 to a custom directory and upgrades it while the old player is closed. Beta 2.1 predates the installer quit event. The job starts the new player with `--start-hidden`, runs Setup again and requires evidence that the file-specific quit signal reached the resident process. It checks the exit code, preferences and installer registration. It then starts the installed player without Mesa, waits for the first nonempty frame through the opt-in timing log and verifies another normal exit before removal.

The job seeds a dummy `spotify:` command with an expandable path. Beta 2.1 must leave it untouched. The upgrade explicitly selects the protocol task. Reinstallation must preserve the new handler, and removal must restore the original command and registry type. This tests the per-user registration. It never writes Windows UserChoice or invokes the dummy player.

A hosted desktop might not have an Explorer tray. The job cannot establish tray visibility, account continuity, automatic restart or the integrity of separately built local binaries.

Keep the manual signed-in check on a disposable Windows account. Never run the installed-player script on a working profile.

## Windows update releases

Use a fresh local build directory for each release. The first-run and publisher probes compare normal SHA-256 reads with unbuffered Windows reads of the packaged binaries. If they disagree, stop distribution and investigate the host. Never regenerate the manifest to match an unexplained change. After the packaged first-run test, run
`python packaging/windows/test-spotirust-upgrade.py <released-exe> <candidate-exe>`
against 0.1.0 Beta 1, Beta 2, Beta 2.1, 0.2.0 Beta 1 and stable 0.2.0. Use a full checkout with the historical installer scripts. The test identifies each baseline by its executable digest and loads the matching script from Git.

The test builds isolated installers with a random AppId and temporary shortcuts. It installs to a custom directory, holds a file lock, verifies that every file is unchanged, and retries without passing a destination. It compares executable bytes even when version strings match. A blocked upgrade must leave the uninstall entry unchanged. After the retry, Windows must list the exact version reported by the new executable. Uninstall must remove the entry and preserve unrelated files. The test disables shell integration and automatic launch. Check exit requests separately with `test-spotirust-lock.py` and verify relaunch on a disposable Windows account.

On the publisher's Windows account, use Python with pywin32 and cryptography.
Run `python packaging/windows/sign-update.py --dist <build-directory>` after verifying the build. The Ed25519 private key is protected by Windows DPAPI outside the checkout. Never replace the public key without an update signed by the previous key that establishes trust in its successor.

Run `python packaging/windows/test-spotirust-update.py --dist <build-directory> --publisher`. This checks the exact set of four assets and compares each signed digest with the tested package. It builds the updater example with the embedded public key, checks rejection of altered signatures, manifests and installer bytes, and stages the verified installer in a temporary folder. It never launches Setup in this mode. The test needs no private key.

Publish the four files in `signed` without renaming them under the exact tag `v<Cargo version>`. Mark beta builds as prereleases. Verify the published asset digests and repeat the probe with the downloaded files.

### Artist photos and shop

Use `--demo-page artist:art0 --demo-show dark,artist-about` with the demo build to start near the bottom of the artist page. Compare a compact window and a wide one, then repeat with `light,artist-about`. The ranking, concert dates and products in this fixture are synthetic. Product links use an invalid domain. Concert buttons use sample IDs and have no corresponding event.

- On the same demo artist, select Artist’s pick. The album should open without starting playback. A pinned item with conflicting identifiers should stay hidden. Open the `artist-audience` preset to check the listening cities and follower count.
- Check that upcoming events are ordered by start time and retain their advertised calendar dates. Now Playing only shows the first two events for the primary artist. Switch songs and make sure no previous dates remain.
- Keep the monthly count and preview inside the photo. Open the full biography with the mouse and keyboard. Only one copy of the text should be visible. Select it, then collapse it again.
- Compare event rows at 372, 880 and 1910 points. Check one, two and three columns respectively. In both themes, scroll a link under the sticky title and click the covered part. Only the visible controls should respond.
- At 1,060 points of available content width, the shop moves alongside the photo. A narrower view stacks its rows below the biography. Product names must leave room for their prices.
- Compare `artist-about` at 1024 × 700 with `artist-playlists` at 2560 × 1440. Check the outside edge of each shaded photo and the last eight points inside it while scrolling at 100%, 125%, 150% and 200% zoom. Both the artist page and Now Playing should have one smooth gradient.
- Preview `artist-about` at desktop width and `artist-playlists` in a narrower panel. Cycle through the photos in both directions. The counter should wrap and the biography should stay put. A single photo has no controls. The gallery loads only the selected photo.
- Open a featured playlist and a playlist by the artist. Verify that selecting a card navigates without starting playback, that the play button targets the right playlist and that expanding a row leaves the other rows alone. The artist overview can contain only a sample. Show all expands the available cards. Missing or unavailable rows should leave no empty headings.
- The [signed-in check](#signed-in-catalog-check) reports gallery, rank and shop availability separately. Missing fields are normal. Confirm there is no rank badge or store heading when data is absent. Switching artists must never reuse the previous artist’s details.

### Now Playing preview and credits

With `--demo-show now-credits-local`, check two main artists and a composer. Select **Show all** to reveal the remixer and featured artist. The narrow fixture has no role metadata. Only its first row should have the main artist label.

Compare `--demo-show now-credits-narrow` with `--demo-show now-credits`. Check the Russian labels in the dark theme and the English labels in the light theme.

- Switch between one short line and several wrapped lines. The preview reserves three rows so **Expand** and **Credits** stay in place. A clipped line shows its full text on hover. A click on a synced line seeks to its timestamp.
- Click **Expand** and check the highlighted line in the full panel. Return to the preview and open **Show all** in Credits. In the narrow fixture verify all five artist links, the album and any label details. In the wide fixture check the composer and guitar roles on one line when space permits. Lee Taylor has no artist link. Expanding the card reveals the producer. Check that performers from the track header remain accessible even if they are missing from the extended list. Switching songs must remove these credits immediately.
- With a narrow Russian panel the follow action should move below the artist role when the two would collide. The English label can fit beside the button.

The preview check looks for all three names and roles in the rendered card. It checks the inline and stacked follow buttons and the space occupied by the second role in the Russian example. The click tests cover expansion, navigation and track changes.

With permission to use the signed-in session, check two public recordings. The test reads only metadata and reports counts. It expects both tracks to credit a main artist, guitarist and composer, including at least one contributor with multiple roles. If the catalog changes, compare the recording before updating the expectation.

```powershell
$env:SPOTIRUST_LIVE_CREDITS = '1'
try {
    cargo test --locked --no-default-features --lib session_reads::live_catalog::live_credits -- --ignored --exact --nocapture
} finally {
    Remove-Item Env:SPOTIRUST_LIVE_CREDITS
}
```

Repeat the comparison in Spotify Desktop and Spotirust on a second test account. Use the same track URI in both clients to avoid confusing editions. Open **Show all** and compare the names, roles and available artist links. Switch tracks while the panel loads, then return to the first song. Record missing or extra roles by track URI without storing account details.

### Discography checks

Run the metadata-only check with a signed-in playback session and network access. The live example depends on the artist’s catalog in the account’s market.

```powershell
$env:SPOTIRUST_LIVE_CATALOG = '1'
cargo test --locked --no-default-features --lib live_album_editions -- --ignored --nocapture
```

Open Imogen Heap, expand Music, then switch between All and Albums. Look for the 2025 anniversary remaster, the 2005 original and the deluxe edition. Each ID should appear once. Check that the remaster opens the correct album and survives loading another page. Singles and guest appearances should not inherit the album cards.

### Profile checks

With the demo build, compare `--demo-show profile-empty` with `--demo-show profile-preview`. Both represent the signed-in user. Top artists and top songs use the data already loaded for Home. Open another profile and verify that neither chart is visible. The create action requires a connection. Opening its dialog must not publish a playlist.

Use `--demo-show profile-library` to simulate a failed profile request. **From your library** can show up to twelve distinct playlists owned by the signed-in listener and explicitly marked public. Open one and retry the profile. Keep the preview visible until the response arrives. On a partially loaded profile, refresh while filtering. Preserve the query, visible cards and last reported count through a failed refresh. A missing catalog page or a final page containing only null entries must preserve the previous cards and offer a retry. A manual refresh starts from the first page even if the previous list could expand. Interrupt a profile request and reconnect. A network failure should retry once at the same offset when the profile is visible, even if the error arrives after reconnection. A rate limit should wait for a manual retry. An empty public shelf with a numeric zero must clear the preview. An empty array with an absent or invalid count must keep the header and allow the account-scoped catalog fallback. Switch to another user and confirm that the first listener’s library never appears.

On an artist page, open the owner of a playlist from its card menu. Return to the same artist and repeat. The second visit should reuse the resolved owner ID while the card remains in memory. An overview with a valid owner link can skip the initial lookup as well. A name alone cannot identify the curator.

Open your own profile from the avatar menu and from a playlist you own. Repeat with a different owner. A successful read of Spotify’s editorial profile alone does not cover this test.

- Compare the first cards with the playlists you made public. A private playlist, a followed playlist and a playlist with unknown visibility must stay out of the library fallback. Do not use the library total as the public count.
- Check follower and following counts independently of playlists. Keep a reported zero, omit unknown values, and confirm the numbers disappear on account switch. In Russian check 11, 21 and 22. At a width of 320 points, the two labels must wrap without covering each other or the action row.
- Test an empty public list separately from missing profile data. A missing list without an explicit zero should trigger a fallback. With no visible rows, at most three library pages load per action. Continue with **Load more**.
- Copy a profile link and reopen it. Include a name with non-ASCII characters. Check the sticky header while scrolling. With a connection, refresh a filtered list and check that a failed refresh preserves the cards and query.
- Open a playlist menu by right-click or Shift+F10. Check that the editor only appears for a playlist you own with a known description and visibility. Compare the play button on the current playlist with another one.
- Deny a continuation, then retry. The loaded cards and search must survive. Check the message in English and Russian. Switch accounts while a page is loading and confirm the old reply is ignored.
- Filter a populated profile and interrupt a refresh. Reconnect and verify that the cards and query survive until a new list arrives. Hide the window while viewing that profile, then restore it. Repeat after navigating away. An inactive profile should release its cards, searches and connections in the tray.
- Expand a public profile twice, filter for a late result and refresh. The requested size should match the last successful expansion. After the final session page, check that **Find more playlists** only appears if a catalog request can run. A partial count remains visible.
- Refresh a list with existing cards when the first pages contain only private or followed playlists. Check the original cards remain through the page limit and a failed continuation. The first page with visible cards replaces the old list. Reaching the end without a public card clears it.
- Repeat once before the playback session connects and once after it connects. Record route, counts and outcome only.

### Followers and following

Start a read before the session is ready or interrupt it by disconnecting. Let the error arrive both before and after the connection recovers. Only the visible list should retry once. Check that the search survives, an ordinary server error waits for manual retry and switching accounts cancels recovery.

Start with `--demo-show profile-following`. Search for a listener and an artist by name. Open an artist, go back, then use **Back** above the grid to see the profile’s playlists again. Check both the narrow light layout and the wide dark layout.

In **Search → Profiles**, look up a loaded listener by name or exact ID. Check duplicate names with the `profile-search` preset. The grid includes the current user, loaded profile names, friend activity, the current connections list and playlist owners from the library and search results. The regular catalog search still runs. This tab does not query a global directory. Paste a profile link for a listener outside the loaded set. Verify that opening a card only navigates and that signing out removes the search results.

Right-click a playlist card with a known owner in Search and choose **View owner’s profile**. Verify that only the profile opens. Repeat on an artist playlist missing from the library. Opening its menu must not fetch metadata. Choose the owner action to resolve the playlist header. Change pages before it arrives and confirm the late response leaves the new page in place. Check that offline menus omit the lookup for unknown owners.

In the artist playlist demo, the first section contains all eight cards. The second has one of five. Check that only the second shows a count. An incomplete section can expand into a grid of available cards, but expansion cannot fetch missing rows. The client keeps up to 100 valid cards per section and ignores unusable totals.

On a partially loaded profile, disconnect the network. Existing cards should stay visible without unreachable paging or retry buttons. Reconnect and verify that paging resumes on request.

On a signed-in profile, select a nonzero count. Check that the selected list replaces the playlists and the other count switches lists. The header uses the reported total. The grid filters up to the first 1,000 returned entries. If fewer names are visible than the reported total, the grid shows its coverage. Check that selecting **Back** or using the navigation arrow restores the playlist search. Switch lists before a response arrives and verify the first response cannot replace the new list. Filter the list, open another listener, then navigate back and forward twice. The original filter and grid should return. Only the most recent grid is retained. The tray and account reset discard it.

With the listener’s permission, inspect the installed session. This reads the public overview first. Only if the overview has no shelf does it read the library metadata for the preview. It does not refresh Web credentials, request owner names or print playlist details.

```powershell
$env:SPOTIRUST_LIVE_PROFILE = 'inspect'
try {
    cargo test --locked --no-default-features --lib session_reads::live_catalog::live_own_profile -- --ignored --exact --nocapture
} finally {
    Remove-Item Env:SPOTIRUST_LIVE_PROFILE
}
```

For acceptance, replace `inspect` with `empty` on an account known to have zero public playlists and `populated` on another account with public playlists. The check fails if the observed shelf does not match. The separate `preview` case requires verified public library cards and a missing shelf. An unconfirmed count, unknown visibility, unusable rows or a library without known public rows cannot certify an empty profile. These checks cover the session response and the preview filter. Check navigation separately.

Set `SPOTIRUST_LIVE_PROFILE` to `catalog` to test the Web fallback on the same account. The check compares the playback and Web identities and reads up to three library pages. It never refreshes the installed grant. If it reports `missing-grant` or `requires-renewal`, retry after the player signs in or renews its session. A result of `public-cards` confirms visible playlists. Neither `no-visible-cards` nor `more-pages` proves that the public profile is empty.

The optional check below reads the signed-in listener’s followers and following via the playback session. It checks that returned destinations are unique profiles or artists. It prints no names or IDs and does not change subscriptions.

```powershell
$env:SPOTIRUST_LIVE_CONNECTIONS = '1'
try {
    cargo test --locked --no-default-features --lib session_reads::live_catalog::live_profile_connections -- --ignored --exact
} finally {
    Remove-Item Env:SPOTIRUST_LIVE_CONNECTIONS
}
```

### Signed-in catalog check

The live test uses the installed playback session and a direct HTTP client. Run it only on a machine where that account and a direct connection may be used. It reads public catalog data without starting a player, advertising a device or modifying a library. The regular test suite skips it.

```powershell
$env:SPOTIRUST_LIVE_CATALOG = "1"
try {
    cargo test --locked --no-default-features --lib session_reads::live_catalog::live_catalog -- --ignored --exact --nocapture
} finally {
    Remove-Item Env:SPOTIRUST_LIVE_CATALOG
}
```

The artist check compares the reported totals with the card counts for each playlist section. It reports paging hints and the number of other fields without logging cursors or owner details. On Radiohead's page it reads the first available playlist from each section and checks whether the owner's public profile supplies a playlist shelf. A missing owner link in the overview does not rule out a working link from the playlist header.

The check compares popular release URIs with Spotify's signed-in artist overview. It separately checks the fallback catalog for distinct IDs and descending dates. Each of Radiohead and Lana Del Rey returned ten ranked entries and twenty entries in the catalog preview. Both returned an explicit positive verification status. Quadrillion returned an explicit negative and three ranked entries. All three overviews supplied a header, biography and play counts. The current header can appear under `headerImage.data.sources`. Fall back to `visuals.headerImage.sources` when needed. A legacy profile flag alone must not trigger the green badge.

For each artist the test passes a real track ID and overview to a separate headless player. It checks the paused track before connection, simulates a ready device, applies the response, resets account state and injects a late response. It neither logs out the listener nor proves that the visible client switches live accounts correctly.

Two editorial playlists supplied an HTTPS desktop header separate from their cover renditions. Both images measured 2660 × 1496 in a separate image check. Keep using the cover if the dedicated URL is missing or invalid and no suitable landscape image exists. These live examples can change by market and date.

The public profile endpoint returns a prefix. Request limits of 100, 200 and 500 returned 84, 147 and 304 owned public playlists for Spotify. All earlier entries were present in each larger response. The reported totals varied, so never use the number of visible cards as a server offset. The client requests larger prefixes on demand up to a limit of 2,000. If the prefix stops growing or reaches that limit, further discovery uses the separate catalog where available.

### Public profiles

1. Open **Profile** from the avatar menu, then open a different profile through a playlist owner. Compare its name, avatar and public playlist count with Spotify. Check an empty profile and a profile with more than 100 owned public playlists.
2. On the larger profile, filter by a title. Select **Find more playlists** above the filter and check that the query survives. Clear the query and verify that the original cards keep their order. The [playlist catalog](https://developer.spotify.com/documentation/web-api/reference/get-list-users-playlists) can start in a different order. Check that additional cards belong to this user, are explicitly public and appear only once.
3. Interrupt a catalog request, retry, then leave and reopen the profile. Check that the first page stays visible during a retry and that a late response cannot replace the new page. Repeat at 1024 × 700 and at 200% zoom on a 4K screen.
4. Open **Listening activity** and select a friend’s name. Check that the profile opens with playback unchanged. Return and repeat with Tab and Enter. Let the list refresh while a name has focus. Enter should still open the same profile. The avatar controls the song. In the offline test, a song change during a click must cancel that action. At 760 × 520 and 250% zoom, check that the first name and song are readable, then scroll to the last name and open it.

### Playlist controls and artwork

Use the Windows demo with `--demo-page playlist:pl1 --demo-show playlist-banner` for the editorial fixture. Omit the show flag for the same playlist with a square cover. The preview tool also accepts `playlist-banner`. The landscape artwork is a test image. Its presence does not establish that Spotify supplies a photo for a particular playlist. Compare image dimensions from the same playlist and snapshot. A named size by itself is insufficient. In one library sample the 60-pixel hint referred to a 64 × 64 file and an unsized image measured 640 × 640.

1. Compare 1196 × 900 and 2316 × 1370 at 100% zoom with both side panels open. Check the owner, save count, contributors and running time. Follow the owner link, go back and enlarge the small cover beside Play.
2. Select the magnifier, type an artist and press Escape. Check that the entire playlist returns. Sort by Artist, reverse direction, then choose Custom order. Check the order again after navigating away and back.
3. At 1024 × 738, verify the square layout and the compact sort button with search active. Repeat with long translated labels, the light theme and a missing track.
4. For performance comparisons, use the same warmed artwork directory and window size. The probe checks the visible page, loaded artwork, row cache, background release and renderer. A missing banner texture fails the banner comparison. The first demo song was added 30 seconds ago, so its label changes once a second during the first half minute.

### Equalizer controls

Run `cargo test --locked --no-default-features --lib equalizer_focus_follows_the_frequency_when_settings_wrap` to check the eleven controls, focus, gain limits and interrupted drags.

The equalizer applies to built-in playback. In the demo build, use `--demo-page settings --demo-show settings-equalizer,eq-user-presets`. Check a wide window and a narrow one in both themes. Each label should sit directly below its slider. Tab to 16 kHz, narrow the window until the bands wrap and press Up or Down to change that band by 0.1 dB. Enter or a double-click resets it to zero. Resize during a drag and verify that the gain holds until the next press.

### Playlist descriptions

Run `cargo test --locked --no-default-features --lib -- playlist_description a_link_in_the_description` for direct links, screen reader actions, clipped text and a small dialog.

Start a demo with `--demo-page playlist:pl1 --demo-show playlist-banner,now-credits --demo-size 1240x800`. Open the truncated description and check that the full sentence is selectable. Press Escape and verify the playlist stays in place. Repeat in the light theme. On a wider page with the whole description visible, plain text should have no action.

For a link crossing the cutoff, the visible letters open the destination and the ellipsis opens the description. Check Tab and Enter as well as a pointer. In a description with right-to-left text, use the full view to reach each link. Spotify links stay in the app, web links open in a browser and unsupported links remain plain text.

### Now Playing and episode rows

Use a Windows demo build with `--demo-page artist:art0 --demo-show now-credits --demo-size 1500x960`. The paused fixture supplies five artists and synchronized sample lyrics. Try the source title, album link, track menu and cover viewer separately. Check the first and last artist links, follow states and the next lyric line. Repeat with `--demo-show now-credits,light` at 1520 × 1660.

Run these regressions without live playback.

```powershell
cargo test --locked --no-default-features --lib -- now_playing_ a_restored_queue_click
```

Hold the pointer down on the artwork, next song or a timed lyric. The tests replace the item or change the output before release. Releasing must do nothing. A fresh click should activate the visible item. The title tests check a single row at 280 and 420 points and keep the full accessible name next to the share button. Compare `--demo-show long-now-playing` and `--demo-show long-now-playing-wide`. Hover or focus an overflowing title. It should pause briefly, slide once and stop. Check that the source and song move independently, leaving the buttons in place. In reduced motion or power saving mode, check the tooltip instead. In a restored queue, a moved song should still play, a missing song should be ignored and a duplicate at the selected position should keep its place.

At 1024 × 738 use `--demo-page episodes`, then `--demo-page show:sh0`. Keep the right panel open. Open the menu on the second episode. The progress bar must end before the menu and a saved episode must offer removal. The episode title, play button and menu must remain independent. Compare the [episode list measurements](performance.md#episode-list-rendering) before changing row virtualization.

## Published Windows update

On publication, the [Windows update workflow](../.github/workflows/published-update.yml) installs 0.1.0 Beta 2, 0.1.0 Beta 2.1 and 0.2.0 Beta 1 on separate disposable Windows runners. For newer stable tags it also starts from 0.2.0. Stable installations stay off the beta channel. Each player checks the live GitHub release feed with its own defaults. The test waits for a verified download, closes the player normally and starts it again. It checks the helper result, first frame, installer registration, settings and the executable against the release ZIP. No Spotify account is used.

Run this workflow manually on the latest published tag only. An older tag will expect the wrong target version. A failed discovery check requires investigation even if the separate fixed-version installer job passed.
