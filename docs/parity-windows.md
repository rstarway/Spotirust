# Windows release reliability review

[Desktop comparison](desktop-inventory.md) · [Existing update checks](testing.md#windows-update-releases)

Beta 2.1 source review. No setup, registry mutation, audio session or live update was performed here. The reported sequence was an automatic close failure followed by DeleteFile error 5 on the installed executable. Those dialogs establish a replacement failure. They do not identify the process or prove a tray, permissions or antivirus cause.

## Follow-up on replacement failures

The development build now asks a compatible installation to exit through its normal quit path. It checks access to the exact target before writing any files. Older versions can still require **Quit** from the tray. Setup stops before replacement when a file remains locked.

The [upgrade test](../packaging/windows/test-spotirust-upgrade.py) now pairs each released executable with its installer script. Beta 1, Beta 2 and Beta 2.1 each passed the locked-file, retry, prior-directory, deleted-shortcut, replacement and removal checks with isolated Inno registration. The development executable still reports Beta 2.1, so the test also compares file contents. A separate [process test](../packaging/windows/test-spotirust-lock.py) covered a delayed exit, independent copies, a Unicode path, an unrelated lock and the no-close option.

The candidate installer and portable ZIP passed payload verification. The extracted ZIP in Russian and an isolated installation in English each handled two cold launches and ten links sent to the running signed-out window. The tests dismissed pending links, checked restart behavior and verified that playback stayed stopped. The Chrome and Edge tests exercised ten local setup forms per browser, including conflicting values and an unrelated website. Live login and a click from Discord still need separate checks.

The isolated installers omit production shell integration and automatic relaunch. A signed update from a real running installation remains a separate release check.

## Beta 2.1 baseline · Reproduce an upgrade with a running or locked executable

[Setup lines 41–45](https://github.com/rstarway/Spotirust/blob/6b730db/packaging/windows/spotirust.iss#L41) request automatic closing and disable automatic restart. [Line 119](https://github.com/rstarway/Spotirust/blob/6b730db/packaging/windows/spotirust.iss#L119) replaces Spotirust.exe in place. [Window teardown](https://github.com/rstarway/Spotirust/blob/6b730db/src/app.rs#L1808) can leave a resident application. No installer-specific exit handshake appears in this script. Closing a visible window alone cannot establish that the image was released.

The [original upgrade test](https://github.com/rstarway/Spotirust/blob/6b730db/packaging/windows/test-spotirust-upgrade.py#L29) explicitly overrides CloseApplications to no and removes the launch and integration code. Its [payload assertions](https://github.com/rstarway/Spotirust/blob/6b730db/packaging/windows/test-spotirust-upgrade.py#L71) remain valuable for custom directories, shortcuts and preservation of unrelated files. A pass cannot certify the reported failure path.

- Keep that isolated test. Add a second Windows VM test using the real script, a disposable Windows user and no playback. Run an upgrade with the old process absent, visible, in tray, and exiting slowly. Repeat with a fixture holding a handle that denies deletion after Spotirust has exited. Test an unwritable destination separately.
- Record setup logs, executable path, matching process IDs, exit times, lock owner when observable and before/after hashes. Test cancellation, release of the lock and retry. A skipped executable must not count as a successful upgrade. Verify the executable version, installation marker, shortcut targets, one uninstall entry, settings and a single relaunch.
- If the resident process holds the image, implement a bounded, cooperative exit for the installation being upgraded. Wait for actual process termination and recheck file availability. A different copy must stay open. If the file remains locked, offer retry or cancellation with the known cause. Avoid killing by image name or requiring elevation as the default response.

## P0 · Protect browser links during removal

[Interactive removal](../packaging/windows/spotirust.iss#L354) can recheck HTTP and HTTPS or allow an explicit override. [Silent removal](../packaging/windows/spotirust.iss#L392) skips the prompts. [The integration code](../src/integration.rs#L431) blocks RemoveRouter while the router is active, but Uninstall also removes web registration and bypasses that check. The resulting Windows default and recovery behavior need a live test. Do not promise automatic browser restoration on this path.

- In an isolated account test HTTP only, HTTPS only, both, neither, and different prior browsers. Repeat silent uninstall, interactive cancel, choose browser, and explicit removal. Verify an unrelated HTTPS page, a Spotify URL and a native Spotify URI after each operation. Inspect the actual selected application as well as the registered commands.
- If silent removal would leave an active route without a working target, return an actionable failure before deleting files. Preserve an explicit interactive override. Check the effective selection again after returning from Settings. Retain the [owner and prior-value checks](../src/integration.rs#L444) and [transaction boundary](../src/integration.rs#L597). Verify a subsequent user-selected handler survives repair and uninstall.
- [Removal invokes the installed application](../packaging/windows/spotirust.iss#L410). Test a missing or damaged executable and an integration failure. Verify whether setup leaves enough state to repair and retry. The registry transaction does not include Inno file operations.

## P1 · Distinguish IPC acceptance from navigation

[Single-instance claim](../src/single_instance.rs#L232) maps answered, declined and unanswered requests to the same surfaced result. [The entry point](../src/entrypoint.rs#L557) returns success in each case. The [listener](../src/single_instance.rs#L259) acknowledges queue insertion before navigation. A caller cannot distinguish an accepted link from a failed delivery. Preserve single-instance behavior while returning a distinct failure for rejection and an indeterminate status for timeout. Avoid blindly replaying requests after an ambiguous acknowledgement.

A second race is plausible during startup. The instance slot is acquired before [staged installation](../src/entrypoint.rs#L626), which may return before the app is created. [Relaunch arguments](../src/entrypoint.rs#L1062) include the initial link. A second link queued in the outgoing process may disappear. Test two distinct links with a controlled barrier between claim and update handoff. Inspect receipt by the replacement process. If reproduced, transfer pending requests or signal a retryable startup state before accepting them.

## P1 · Verify the signed handoff end to end

[Updater configuration](../src/updates.rs#L41) specifies the Spotirust repository, embedded publisher key and prerelease policy. [Installation detection](../src/updates.rs#L49) checks executable name, installer marker and portable exclusions. The [release probe](testing.md#windows-update-releases) stages a verified download without running setup. Verify the full path separately.

1. Use a disposable installed build and a correctly signed newer candidate. Check manual restart, next-start installation, disabled automatic updates and deliberate downgrade. Confirm portable and development builds remain untouched.
2. Run each with a normal start, tray login and incoming link. [Receipt handling](../src/entrypoint.rs#L1084) can intentionally surface a hidden launch. Check one visible result, correct destination and no setup loop after failure.
3. Interrupt the download, reject a modified payload, hold the executable lock and cancel setup. Verify the previous application still launches, the failure is visible, the next clean retry succeeds and user link choices survive. Keep helper and setup logs free of personal URLs and credentials.
