<p align="center">
  <img src="docs/brand/spotirust.png" width="100%" alt="Spotirust 0.3.0 — a native Spotify client for Windows">
</p>

<p align="center">
  <a href="https://github.com/rstarway/Spotirust/releases/download/v0.3.0/spotirust-v0.3.0-x86_64-pc-windows-msvc-setup.exe"><img src="docs/brand/windows.svg" width="258" alt="Download the Windows x64 installer"></a>
  &nbsp;
  <a href="https://github.com/rstarway/Spotirust/releases/download/v0.3.0/spotirust-v0.3.0-x86_64-pc-windows-msvc.zip"><img src="docs/brand/portable.svg" width="173" alt="Download the portable ZIP"></a>
</p>

<p align="center">
  <a href="https://github.com/rstarway/Spotirust/releases/tag/v0.3.0"><strong>What’s new in 0.3.0</strong></a> &nbsp;·&nbsp;
  <a href="#first-sign-in">First sign-in</a> &nbsp;·&nbsp;
  <a href="#updates">Updates</a> &nbsp;·&nbsp;
  <a href="https://github.com/rstarway/Spotirust/releases/download/v0.3.0/checksums.txt">Checksums</a>
</p>

<p align="center">Windows x64 &nbsp;·&nbsp; Spotify Premium &nbsp;·&nbsp; Guided setup for a personal Spotify app</p>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/playlist-light.png">
  <img src="docs/screenshots/playlist.png" alt="Late night focus in Spotirust, with the library on the left and Now Playing on the right" width="100%">
</picture>

## Follow a playlist back to its creator

Click the name under a playlist title to see what else that listener has made. Search their loaded public playlists, open one, then go back to your place. On your own profile, you can also see your top tracks and artists.

<p>
  <a href="docs/screenshots/profile.png"><img src="docs/screenshots/profile.png" width="49%" alt="Public playlists and a listener profile in the light theme"></a>
  <a href="docs/screenshots/following.png"><img src="docs/screenshots/following.png" width="49%" alt="The same listener’s Following list in the dark theme"></a>
</p>

## Explore albums and credits

Open **Music → Show all** on an artist page to browse releases by date. Spotirust keeps originals, deluxe editions and remasters separate when Spotify supplies them. In **Now Playing → Credits**, select a linked musician to explore their work.

<p>
  <a href="docs/screenshots/artist-dark.png"><img src="docs/screenshots/artist-dark.png" width="49%" alt="An artist’s popular tracks and monthly listeners"></a>
  <a href="docs/screenshots/about.png"><img src="docs/screenshots/about.png" width="49%" alt="About the artist, with a photo gallery, audience rank and merch"></a>
</p>

## Listen while you work

- **Jump to a line.** Select a synced lyric to seek, or expand the lyrics to fill the window.
- **Open a shared playlist.** Set up [links from Discord](docs/windows.md#opening-a-link-from-discord) to browse without interrupting the current song.
- **Close to the tray.** Spotirust releases the renderer and cached artwork. In a [paused Windows demo](docs/performance.md#spotirust-and-spotifast-on-the-same-pc), private memory fell from 73.6 to 16.9 MiB in 17 seconds.
- **Stay on this PC.** Switch on [Local only until exit](docs/windows.md#local-only-playback) to keep new playback commands on this computer.

<p>
  <a href="docs/screenshots/lyrics.png"><img src="docs/screenshots/lyrics.png" width="49%" alt="An album with synced lyrics in the right panel"></a>
  <a href="docs/screenshots/fullscreen.png"><img src="docs/screenshots/fullscreen.png" width="49%" alt="Expanded lyrics next to the album cover"></a>
</p>

<sub>These Windows screenshots show the [Spotirust demo profile](src/demo.rs). Artwork from [Lorem Picsum](https://picsum.photos/). [Home](docs/screenshots/home.png) · [Light theme](docs/screenshots/artist-light.png)</sub>

## First sign-in

1. Run the **Windows installer** or extract the **portable ZIP** to a writable folder.
2. Choose **Connect Spotify**. Spotirust can fill in the registration form in Chrome or Edge. Review it and save it on Spotify’s website. If you already have a registration, [reuse it](docs/windows.md#personal-setup-on-windows).
3. Approve access on Spotify’s website. Spotirust loads your library automatically. Follow the [Windows guide](docs/windows.md#sign-in) to set up playback on this PC.

## Updates

Installed copies of 0.2.0 and later check GitHub every 15 minutes while online on an unmetered network. Open **Settings → About** to check now. Once the download is ready, choose **Restart to update** or fully quit and reopen the player. Closing to the tray keeps it running.

[Earlier betas and portable copies](docs/windows.md#updates) have different update steps. The updater verifies the [signed checksum list](https://github.com/rstarway/Spotirust/releases/download/v0.3.0/checksums.txt.sig) and the installer’s SHA-256 digest. The installer has no Windows Authenticode signature.

<details>
<summary><strong>Build from source</strong></summary>

On Windows x64, install Git, rustup with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. The repository [pins the Rust toolchain](rust-toolchain.toml).

```powershell
cargo build --release --locked --no-default-features
.\target\release\spotifast.exe
```

The Cargo package and unpackaged executable retain the upstream name. This build excludes MilkDrop and projectM.

</details>

[Contributing](CONTRIBUTING.md) · [Packaging](CONTRIBUTING.md#packaging) · [Windows tests](docs/testing.md) · [Performance](docs/performance.md) · [Roadmap](TASKS.md) · [Privacy](docs/privacy.md)

## Credits and license

Spotirust is a Windows client built with Rust and egui, forked from [Spotifast 0.18.0](https://github.com/crmne/spotifast/tree/7a1ea40) by Carmine Paolino. It is distributed under the [MIT license](LICENSE). See [third-party notices](THIRD-PARTY-NOTICES.txt).

Spotirust is independent of Spotify AB. All trademarks belong to their respective owners.
