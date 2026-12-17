# Contributing to Spotirust

Start with the [Windows build prerequisites](README.md#build-from-source). Keep each change focused on one behavior and include a regression test that fails without the fix. For a bug report, include the app version, Windows version, steps, expected behavior and actual result. Remove personal data, tokens, authorization URLs and account details from logs and screenshots.

## Where to start

| Area | Entry points | Invariant |
| --- | --- | --- |
| Desktop lifecycle | [entrypoint.rs](src/entrypoint.rs), [app.rs](src/app.rs) | The background app outlives each native window. A closed window must release its graphics resources. |
| UI and navigation | [ui](src/ui), [model.rs](src/model.rs) | Views emit actions. Apply them after drawing. Keep blocking I/O off the UI thread. |
| Sign-in and playback | [auth.rs](src/auth.rs), [backend.rs](src/backend.rs), [player.rs](src/player.rs) | Keep consent explicit and avoid changing playback or the output device during navigation. |
| Artwork | [images.rs](src/images.rs) | Bound caches and release obsolete textures. Check steady use and repeated navigation separately. |
| Windows links | [link.rs](src/link.rs), [integration.rs](src/integration.rs) | Keep link handling reversible and preserve later user choices. |

Use English for code comments, documentation and commit subjects. Update user-facing strings with their translations. For visible changes, compare small and large windows in both themes and check keyboard access. Keep captures and runtime profiles outside the repository.

When adding a gettext message, update the [template](assets/i18n/spotifast.pot) and every [language catalog](assets/i18n) together. Preserve named placeholders such as `{query}`. Run `cargo test --locked --no-default-features --test localization` to check catalog coverage and plural forms. Remember to include labels passed through a variable, such as Browse categories.

## Checks

Run the same [script](packaging/windows/check-spotirust.ps1) as the [Windows workflow](.github/workflows/windows.yml) from PowerShell.

```powershell
.\packaging\windows\check-spotirust.ps1
```

It checks formatting, runs Clippy with warnings as errors and exercises the normal and instrumented builds. Pass `-SkipAudioDeviceTests` to skip the two tests that open the default audio output in both suites. CI runs both tests. For a shorter development loop, run the library tests first.

```powershell
cargo test --locked --no-default-features --lib
```

Use the [Windows testing guide](docs/testing.md) when changing installation, sign-in or rendering. Live sign-in, hardware comparisons and interactions with the Windows shell require separate verification.

## Packaging

Install Inno Setup 6 and Python 3.10 or later. Make sure `python` is on PATH, then run

```powershell
.\packaging\windows\build-spotirust.ps1
```

Pass `-Compiler` if `ISCC.exe` is outside `%LOCALAPPDATA%\Programs\Inno Setup 6`. The script rebuilds the production binary from the locked dependency set. The installer and portable ZIP include the license and third-party notices. Distribute the complete ZIP.

Before writing checksums, the build reads each ZIP entry and runs the freshly compiled installer in verification mode. Setup extracts its payload into its temporary folder, logs the file hashes and exits before installation. Both packages must match the executable, license and notices from this checkout. Setup must also contain the Windows icon. Use a fresh `-OutputDirectory` for each candidate and discard the output if any step fails.

Run the [packaged first-run test](docs/testing.md#packaged-first-run) against the exact output directory. It verifies checksums, version, help text, installer and ZIP contents, and signed-out startup. Repeat it after rebuilding or signing the candidate.

To prepare versioned files for review, choose a new directory and run

```powershell
python packaging/windows/test-spotirust-first-run.py --dist dist --stage target/windows-candidate
```

After all checks pass, the command copies the installer and portable ZIP, verifies both copies against the original hashes and writes `SHA256SUMS.txt` under the new names. It refuses to overwrite an existing directory. Staging is local and does not sign files, create a Git tag or publish a release.

| File | Purpose |
| --- | --- |
| `Spotirust.exe` | Standalone executable for local testing |
| `Spotirust-Setup.exe` | Per-user Windows installer |
| `Spotirust-Portable.zip` | Extractable build with notices |

The script defaults to personal setup. For an authorized test group, `-PublicClientId` embeds a public registration ID in the executable. Never pass secrets or tokens. See [Spotify's access tiers](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers).

## Third-party notices

After changing dependencies, features, the project license or bundled asset notices, build for Windows and run `python packaging/windows/notices.py` from the repository root with Python 3.10 or later. Review the [generated notices](THIRD-PARTY-NOTICES.txt). For new dependencies and assets, check attribution, license terms and source availability.

Run `python packaging/windows/notices.py --check` to compare the complete bundle against the local Cargo cache and the license files in this checkout. This leaves files untouched and accepts both LF and CRLF line endings. CI, the installer build and the packaged first-run test run this check. A mismatch stops packaging before Inno Setup runs. Review new assets separately because the generator only covers the files it knows about.
