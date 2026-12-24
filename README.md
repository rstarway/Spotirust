<p align="center">
  <img src="docs/brand/spotirust.png" width="100%" alt="Spotirust — a native Spotify client for Windows">
</p>

<p align="center">
  <a href="https://github.com/rstarway/Spotirust/releases/download/v0.2.0-beta.1/spotirust-v0.2.0-beta.1-x86_64-pc-windows-msvc-setup.exe"><img src="docs/brand/windows.svg" width="258" alt="Download the Windows x64 installer"></a>
  &nbsp;
  <a href="https://github.com/rstarway/Spotirust/releases/download/v0.2.0-beta.1/spotirust-v0.2.0-beta.1-x86_64-pc-windows-msvc.zip"><img src="docs/brand/portable.svg" width="173" alt="Download the portable ZIP"></a>
</p>

<p align="center">
  <a href="https://github.com/rstarway/Spotirust/releases/tag/v0.2.0-beta.1"><strong>0.2.0 Beta 1</strong></a> &nbsp;·&nbsp;
  <a href="#first-sign-in">Setup</a> &nbsp;·&nbsp;
  <a href="https://github.com/rstarway/Spotirust/releases/download/v0.2.0-beta.1/checksums.txt">Checksums</a>
</p>

<p align="center">Requires Windows x64 and Spotify Premium. Spotirust helps you register a personal app at first sign-in.</p>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/artist-light.png">
  <img src="docs/screenshots/artist-dark.png" alt="Bonobo’s artist page with the library, popular tracks and Now Playing" width="100%">
</picture>

## Why Spotirust

Browse a playlist, check the queue and follow the lyrics without leaving the player. Spotirust is built with Rust and egui.

- **Keep listening in the background.** Closing the window to the tray frees the renderer and cached artwork. In a [paused Windows demo](docs/performance.md#spotirust-and-spotifast-on-the-same-pc), private memory fell from 73.6 MiB to 16.9 MiB in about 17 seconds.
- **Open a link without changing the song.** Go straight to a shared playlist, album or artist. You can [route links from Discord](docs/windows.md#opening-a-link-from-discord) and keep your usual browser for other sites.
- **Find a track you saved.** Press <kbd>Ctrl</kbd> + <kbd>K</kbd> to jump to an artist, then search your liked songs on their page.
- **Keep playback local.** Use [Local only until exit](docs/windows.md#local-only-playback) to limit new playback commands to this PC for the session.

## Inside the player

<p>
  <a href="docs/screenshots/home.png"><img src="docs/screenshots/home.png" width="49%" alt="Home with shortcuts, recommendations and mixes"></a>
  <a href="docs/screenshots/playlist.png"><img src="docs/screenshots/playlist.png" width="49%" alt="Late night focus playlist and the upcoming queue in the light theme"></a>
</p>

**Home and playlists** · Page through mixes or pick up an unfinished podcast. Open a playlist owner’s profile to see their public playlists.

<p>
  <a href="docs/screenshots/lyrics.png"><img src="docs/screenshots/lyrics.png" width="49%" alt="Fragments album with synchronized lyrics in the right panel"></a>
  <a href="docs/screenshots/fullscreen.png"><img src="docs/screenshots/fullscreen.png" width="49%" alt="Expanded lyrics next to the album cover"></a>
</p>

**Synced lyrics** · Follow along beside an album or expand the lyrics to fill the window. Select a line to jump to that point in the track.

<sub>Captured on Windows with the [sample library](src/demo.rs) and [Lorem Picsum](https://picsum.photos/) artwork. Click a thumbnail to see it full size.</sub>

## First sign-in

1. Open Spotirust and choose **Connect Spotify**. The setup assistant can fill in the registration form in Chrome or Edge without an extension.
2. Review and save the form, then approve access on Spotify’s website. If your build already has a registration, choose **Sign in with Spotify** instead.
3. Your library loads automatically. Follow the [Windows guide](docs/windows.md#sign-in) to set up playback on this PC or reuse an existing registration.

The installer has no Windows Authenticode signature. The built-in updater verifies the publisher’s signature on the [checksum list](https://github.com/rstarway/Spotirust/releases/download/v0.2.0-beta.1/checksums.txt) before installation.

<details>
<summary><strong>Updating from an earlier version</strong></summary>

Installed copies of 0.1.0 Beta 2 and Beta 2.1 check on launch and daily. Starting with 0.2.0 Beta 1, Spotirust checks every 15 minutes while running. Open **Settings → About** to check now. After the download, choose **Restart to update** or fully quit and reopen the player. Closing to the tray keeps the current version running.

For 0.1.0 Beta 1, quit from the tray and run Setup once. ZIP users update manually. See [Windows updates](docs/windows.md#updates).

</details>

## Build from source

On x64 Windows, install Git, Rust via rustup with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. The repository [pins the Rust toolchain](rust-toolchain.toml). Run these commands from the repository root.

```powershell
cargo build --release --locked --no-default-features
.\target\release\spotifast.exe
```

The Cargo package and unpackaged executable use the upstream name `spotifast`. This build excludes MilkDrop and projectM.

[Contributing](CONTRIBUTING.md) · [Packaging](CONTRIBUTING.md#packaging) · [Windows tests](docs/testing.md) · [Performance](docs/performance.md) · [Roadmap](TASKS.md) · [Privacy](docs/privacy.md)

## Credits and license

Spotirust is a fork of [Spotifast 0.18.0](https://github.com/crmne/spotifast/tree/7a1ea40) by Carmine Paolino. It is distributed under the [MIT license](LICENSE). See [third-party notices](THIRD-PARTY-NOTICES.txt).

Spotirust is independent of Spotify AB. All trademarks belong to their respective owners.
