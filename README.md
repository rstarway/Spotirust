<h1 align="center">
  <img src="packaging/windows/spotify_icon.png" width="80" height="80" alt="">
  <br>
  Spotirust
</h1>

<p align="center">A native Spotify client for Windows, built with Rust and egui.</p>

<p align="center">
  <a href="#build-from-source">Build</a> &nbsp;·&nbsp;
  <a href="docs/windows.md">Setup</a> &nbsp;·&nbsp;
  <a href="docs/privacy.md">Privacy</a> &nbsp;·&nbsp;
  <a href="docs/performance.md">Memory</a> &nbsp;·&nbsp;
  <a href="TASKS.md">Roadmap</a>
</p>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/artist-light.png">
  <img src="docs/screenshots/artist-dark.png" alt="The artist page for Bonobo in Spotirust, with the library on the left and Now Playing on the right" width="100%">
</picture>

## Download for Windows x64

**[Installer](https://github.com/rstarway/Spotirust/releases/download/v0.2.0-beta.1/spotirust-v0.2.0-beta.1-x86_64-pc-windows-msvc-setup.exe)** · [Portable ZIP](https://github.com/rstarway/Spotirust/releases/download/v0.2.0-beta.1/spotirust-v0.2.0-beta.1-x86_64-pc-windows-msvc.zip) · [Checksums](https://github.com/rstarway/Spotirust/releases/download/v0.2.0-beta.1/checksums.txt) · [0.2.0 Beta 1 release notes](https://github.com/rstarway/Spotirust/releases/tag/v0.2.0-beta.1)

**Already installed?** Versions 0.1.0 Beta 2 and Beta 2.1 check on launch and daily. To get the release now, open **Settings → About** and check for updates. Once downloaded, choose **Restart to update** or fully quit and reopen the player. Version 0.2.0 Beta 1 [checks every 15 minutes](docs/windows.md#updates). For 0.1.0 Beta 1, quit from the tray and run Setup once. ZIP users update manually.

The installer has no Windows Authenticode signature. This beta requires Spotify Premium and a registration for your account. Read [first sign-in](#first-sign-in) before installing. Spotirust is an independent fork of [Spotifast](https://github.com/crmne/spotifast).

## Why Spotirust

- **Close to tray.** Spotirust releases the renderer and in-memory artwork. In a [paused 1280×800 demo](docs/performance.md#spotirust-and-spotifast-on-the-same-pc), private RAM fell from **73.6 MiB** to **16.9 MiB** about 17 seconds after closing the window. Spotifast used **59.8 MiB** open and **56.1 MiB** in the background on the same PC.
- **Open shared music without interrupting playback.** Set Spotirust as the player for `spotify:` links. The optional [Spotirust Links router](docs/windows.md#opening-a-link-from-discord) opens shared music from Discord and forwards other sites to your browser.
- **Block remote controls.** Choose [Local only until exit](docs/windows.md#local-only-playback) to limit new playback commands to this PC. Windows still selects the audio output.
- **Pick up a podcast.** Home → Podcasts shows followed shows and unfinished episodes. Search for new shows or open your saved episodes from the same tab.
- **Keep Spotify installed.** [Switch players](docs/windows.md#spotify-links-on-windows) without changing what starts with Windows. Restore the previous player from Settings.

<p align="center">
  <a href="docs/screenshots/playlist.png"><img src="docs/screenshots/playlist.png" alt="A playlist and its queue in the light theme" width="49%"></a>
  <a href="docs/screenshots/lyrics.png"><img src="docs/screenshots/lyrics.png" alt="An album with synchronized lyrics in the dark theme" width="49%"></a>
</p>

<p align="center"><em>Playlist and queue · Album and lyrics</em><br>Captured with the built-in <a href="src/demo.rs">sample library</a> and <a href="https://picsum.photos/">Lorem Picsum</a> artwork.</p>

## New in 0.2.0 Beta 1

[This beta](TASKS.md#road-to-020) adds paging arrows on Home, a collapsible Now Playing panel, artist release shelves and searchable liked tracks on artist pages. Public profiles reuse the owner name and picture returned with their playlists.

The Windows [sign-in guide](docs/windows.md#sign-in) now follows the app language in all 17 bundled languages. It includes a countdown, a way to resume after saving and a manual option. Spotify still handles consent in your browser.

## Build from source

On x64 Windows, install Git, Rust via rustup with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. The repository [pins the Rust toolchain](rust-toolchain.toml). Run these commands from the repository root.

```powershell
cargo build --release --locked --no-default-features
.\target\release\spotifast.exe
```

The Cargo package and unpackaged executable use the upstream name `spotifast`. This build excludes MilkDrop and projectM.

## First sign-in

Choose **Connect Spotify** to set up a personal Spotify app. This path requires Spotify Premium. A [Personal registration](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers) covers its owner and up to five invited accounts. The assistant can fill in the form in Chrome or Edge without an extension. Review and save the form yourself, then approve access on Spotify’s website.

If your build already includes a registration you can use, select **Sign in with Spotify**. Your library loads after authorization. Playback on this PC has a separate setup step. See the [sign-in guide](docs/windows.md#sign-in) for existing registrations and recovery.

## Contributing

Start with the [code guide](CONTRIBUTING.md) and [Windows tests](docs/testing.md). The [packaging instructions](CONTRIBUTING.md#packaging) cover the installer, portable ZIP and checksums.

## Credits and license

Spotirust is a fork of [Spotifast 0.18.0](https://github.com/crmne/spotifast/tree/7a1ea40) by Carmine Paolino, distributed under the [MIT license](LICENSE). See [third-party notices](THIRD-PARTY-NOTICES.txt).

Spotirust is independent of Spotify AB. All trademarks belong to their respective owners.
