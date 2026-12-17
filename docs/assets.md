# Windows asset sources

The 0.1.0 review uses [Spotifast 0.18.0](https://github.com/crmne/spotifast/tree/7a1ea4083723e237a96d580bd89741eef745c67a) as its baseline. The 76 tracked files under `assets/fonts`, `assets/icons`, `assets/skins` and `assets/cast` matched that revision after line-ending normalization. This comparison establishes where the files came from. It does not establish permission to use third-party brands.

## Embedded skins

All three [archives](../assets/skins) matched upstream byte for byte and passed ZIP integrity checks on 15 December 2026.

| Archive | Contents | Source |
| --- | --- | --- |
| `spotifast.wsz` | 17 bitmaps and two text files | [Classic skin generator](../examples/default_skin.rs). The [original commit](https://github.com/crmne/spotifast/commit/11a7153) describes drawing a new skin for the Winamp format. |
| `spotifast-ribbon.wmz` | 52 PNGs, two scripts, a layout and a color table | [Tall artwork and layout](../assets/skins/ribbon). The [upstream author](https://github.com/crmne/spotifast/commit/5bc072e) describes generated artwork. |
| `spotifast-wide.wmz` | 52 PNGs, two scripts, a layout and a color table | [Wide artwork and layout](../assets/skins/wide), introduced in [Spotifast Wide](https://github.com/crmne/spotifast/commit/d14b0c5). |

Both WMZ files contain the shared `ribbon.js` and their own `shape.js`. The scripts matched the checked-in sources. The [generator](../examples/ribbon_skin.rs) expands the equalizer placeholder in each layout, which explains why the archived layouts differ from the templates.

## Windows icons

Both files first appear in the Spotirust repository in `ae2d5e7`. The current files matched that commit byte for byte on December 16, 2026. Spotifast 0.18.0 had no PNG at this path, and its ICO had a different SHA-256 digest (`4fae8af94ea5716a6ca31066b77bd87d73c5d69041e0cef198401cc0a4a4a075`).

| File | Use | SHA-256 |
| --- | --- | --- |
| [spotify_icon.png](../packaging/windows/spotify_icon.png) | 128 × 128 PNG for the README, window and tray | `d1db93f04f04e8bf4d3fe813f77fd501b471ab06cce951242b7e2b632709a299` |
| [spotifast.ico](../packaging/windows/spotifast.ico) | 16, 32, 48, 64, 128 and 256 px icons for the executable, installer and shortcuts | `1f93024206e7444c20077df0e6ea3c92959b6bc61d65a3e5fd9e3b9a5f6b245f` |

The repository history does not identify the original designer or provide a separate permission record for these two files. Keep this item open in the release checklist.

## Attribution and open questions

The [notice generator](../packaging/windows/notices.py) includes the project MIT license and the notices for Inter, Noto Emoji, Lucide and Feather. Packaging verifies the generated text against the checkout and the local dependency cache.

The Windows [runtime logo](../packaging/windows/spotify_icon.png) and [Setup icon](../packaging/windows/spotifast.ico) require separate review under the [Spotify branding guidelines](https://developer.spotify.com/personal/documentation/design). The [sample library](../src/demo.rs) requests seeded Picsum photos. A seed alone does not document the creator or the terms for a particular photo in a screenshot. See the [release checklist](../TASKS.md#release-review) for outstanding work.
