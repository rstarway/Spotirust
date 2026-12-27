# Data and privacy in the Windows beta

Spotirust uses your Spotify account to show your library and control playback. This page describes what the Windows preview does and which controls you can use on a shared PC.

## What leaves your PC

- **GitHub** receives version checks and update downloads from installed Windows copies starting with Beta 2. Requests include your IP address and app version. Turn off automatic checks and installation under **Settings → Updates**. See [Windows updates](windows.md#updates).
- **Spotify** handles sign-in in your browser. The Windows setup assistant can inspect the active Spotify developer page in Chrome or Edge, fill empty fields and read the saved application's public ID from the address. You decide whether to accept the terms and save. You can [set up manually](windows.md#personal-setup-on-windows) instead.
- **Spotify and its media hosts** receive requests for your profile, library, searches, artwork, available devices and playback. Changes you make to playlists or saved tracks can appear on other devices connected to your account.
- **Spotirust Links** is optional on Windows. If you choose it for HTTP or HTTPS, Windows passes all external addresses for that protocol to the router. It checks them locally, sends supported Spotify destinations to the player and passes other sites to your previous browser. It saves browser identifiers for forwarding. To disable it, [choose your browser again](windows.md#opening-a-link-from-discord).
- **Short links** require a network lookup of the share code. Pasting one into Search waits for you to open it. See [link handling](windows.md#opening-a-link-from-discord).
- **Recording credits** in the 0.3.0 preview send the current track URI to Spotify when you view the card. Spotirust holds one response in memory and discards it on a new lookup, closing to the tray or signing out.
- **Lyrics** may come from Spotify, a local file or [LRCLIB](https://lrclib.net/). An LRCLIB lookup sends the track title and artist, plus album and duration when available.

## What stays on this PC

The app stores sign-in grants using platform storage. It also keeps preferences, session state, recent searches, local listening history, library snapshots, media caches and diagnostic logs. The installer and ZIP builds share a Windows profile. Anyone using the same Windows account may be able to read local data.

| What you want to remove | What to do |
| --- | --- |
| A recent search | Use the × beside the entry. Signing out clears the recent search list. |
| Public profile searches | The loaded playlist filter belongs to the current profile. Switching profiles or signing out drops it. Signing out clears the in-memory owner names and picture references. Cached image files have separate storage controls. |
| Local play history | Before signing out, use **Settings → Storage → Clear history** and wait for confirmation. Spotirust retains up to 500 plays per account across sign-outs. A successful clear writes an empty local list. New plays can populate it again. |
| Artwork or audio | Use **Clear artwork** or **Clear audio** in Storage. The app can cache items again on the next visit. |
| Saved sign-in and library data | Use **Settings → Account → Sign out**. This requests removal of saved access and cached library, playlist, Home and Liked Songs data. |
| Spotify account access | Review connected apps on [Spotify](https://www.spotify.com/account/apps/). Removing access there does not clear local files. |

Signing out leaves preferences and can leave logs, cached lyrics and account-specific history on disk. The browser may remain signed in. Clearing local history does not remove Spotify’s record of plays. See [signing out on a shared PC](windows.md#signing-out-on-a-shared-pc) for the order of steps and possible failures.

The development build replaces web links and Spotify URIs in diagnostic messages with `<link>`. Web API request logs keep the route, status and elapsed time. For example, a profile request appears as `/users/:id/playlists`. These filters apply to new messages. Local file paths, device names, free text and older logs can still contain personal details.

When reporting a problem, include the app version and steps to reproduce it. Remove account details, browser addresses, private playlist names and sign-in information from screenshots and logs.
