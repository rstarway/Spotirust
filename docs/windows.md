# Spotirust on Windows

## Choose a build

- **Installer** installs Spotirust for the current Windows user. It leaves the existing player and startup settings alone unless you choose otherwise.
- **Portable ZIP** runs from the extracted folder. The installed and extracted copies share the same user profile and running instance. Restore any links registered from the ZIP before moving or deleting its folder.

Use **Ctrl+K** to find a command, playlist or artist. From the **•••** menu, press **Enter** on **Command Palette** to open the list. Press **Enter** again to run the selected command. **Ctrl+M** toggles the floating player. To keep playback on this PC for the current session, open **•••** and enable the local playback restriction.

### Updates

**0.2.0 Beta 1 and later** check the installed executable before replacement. Setup requests a normal exit from a compatible running copy and waits up to 15 seconds. The client saves state through its usual Quit action. Older releases through Beta 2.1 need a manual Quit from the tray. If the file stays locked, close the app fully and retry. Setup respects `/NOCLOSEAPPLICATIONS`. Quit before uninstalling.

To test this without a Spotify session, run `cargo test --locked --no-default-features --lib --no-run`, then pass the emitted test executable to `python packaging/windows/test-spotirust-lock.py <test-executable>`. The test uses two independent copies and an isolated installer without shortcuts or registration.

**From 0.1.0 Beta 1** — quit Spotirust from the tray, then run the latest installer once using the same Windows account. Leave your old installation in place. Setup finds its folder and keeps your sign-in, library cache and link choices. You can turn the Windows title bar back on by disabling **Custom title bar**.

**Installed copies** check [GitHub Releases](https://github.com/rstarway/Spotirust/releases) at startup. Versions 0.1.0 Beta 2 and Beta 2.1 check again daily. Starting with 0.2.0 Beta 1, the interval is 15 minutes. Checks wait on metered networks and in offline mode. Beta builds include newer prereleases. After upgrading to stable 0.2.0, the player only offers stable releases. Spotirust verifies the publisher signature on the checksum list and the SHA-256 digest of the installer before applying it. The installer itself does not have a Windows Authenticode signature.

When the download is ready, select the update indicator and **Restart to update**, or fully quit and reopen the player later. Closing to the tray keeps the current version running. The update helper backs up the executable and restores it if installation fails or the new version fails to confirm startup. This only rolls back the executable. It does not undo changes to the profile or installer inventory.

Use **Settings → Updates** to turn off automatic checks or automatic installation. **Settings → About** includes a manual check. For the portable ZIP, quit Spotirust and extract the new archive manually.

### Graphics and startup

The Windows x64 build tries Direct3D 12 first. If initialization fails, it tries OpenGL. If the window still cannot open, check that Windows is using the graphics driver for your GPU. The fallback needs OpenGL 2.0 or newer. In a virtual machine, check that graphics acceleration is enabled and that the guest graphics driver is installed.

When reporting a startup problem, include the Windows version, GPU model, driver version and the exact message. Mention if it happened in a remote desktop session or a VM. Omit account details and private file paths.

### Licenses

Open **Settings → About → Licenses** to read the MIT license without a network connection. **Third-party notices** opens the bundled text file with your default viewer. If you moved only the executable, extract the full ZIP or reinstall so that `THIRD-PARTY-NOTICES.txt` and `LICENSE.txt` are beside `Spotirust.exe`.

## Sign in

Sign in on Spotify's website. No browser extension is required.

If your build already has a registration your account can use, select **Sign in with Spotify** and approve access. Spotirust loads your library automatically. Local playback has a separate setup step.

In the 0.2.0 development build, the setup instructions and countdowns use the language selected in Spotirust. The Spotify website can use another language. The instructions retain the field names **Client ID**, **Client Secret** and **Redirect URIs** so you can identify them on the dashboard. Never paste a Client Secret into Spotirust.

### Personal setup on Windows

If you are already signed in but still need to register the app, open **Settings → Account → Setup guide**. You can read the steps and copy the redirect address offline. **Open Spotify dashboard** starts the browser. The guide disappears once the registration is in use.

If your build has no registration, you need Spotify Premium. The built-in assistant works with Chrome and Edge.

1. Select **Connect Spotify**. Keep the **Create app** tab active. The assistant waits up to 15 seconds from the click for the fields to appear on a recognized page. It fills only empty fields. Switching away from the form or closing it stops the attempt. If the fields are filled, skip to step 3.
2. If Spotify asks you to sign in or the form takes longer to load, sign in on Spotify and open **Create app**. Select **Retry sign-in** in Spotirust and return to the form within 15 seconds. To reuse an existing registration, select **Open dashboard**, open your app with the redirect URI `http://127.0.0.1:8989/login` and retry with that page open.
3. Check that the redirect URI appears in the list. If it is still in the input field, click **Add**. Select **Web API** if Spotify shows a product picker. Review the terms and select **Save** if you agree. Keep the tab active. Spotirust watches the same document for up to 90 seconds and starts sign-in when the saved app URL appears.
4. Approve access on Spotify's website.

**Still waiting after Save?** Select **Saved, sign in** in Spotirust right away, then switch back to the saved app in Chrome or Edge within 15 seconds. Spotirust reads the app ID from that page's address and leaves the form alone. If you miss the tab, choose **Open dashboard**, open the app you just saved, then choose **Retry sign-in** and return to the saved tab. Repeating this step only checks for the saved app. You do not need to create another one.

The first countdown gives you 15 seconds to switch tabs. A separate 90-second countdown starts once the assistant has filled the form. It limits automatic detection only. You can still save the form and use **Saved, sign in** later. Leave Spotify in front. You do not need to click **Cancel** to continue. If Spotify reports an invalid redirect URI during authorization, select **Trouble signing in?** in Spotirust, then **Copy**. This copies only the local redirect address. Add it to **Redirect URIs** on the Spotify dashboard, save and retry.

Press **Esc** in Spotirust to stop the setup assistant while it waits for the browser. You can retry from the same screen. Press **Esc** again to go back. In manual setup, **Esc** closes expanded proxy settings first, then works like **Back** when available. Leaving setup clears the draft. It does not delete a registration you saved on Spotify.

If you decline access or Spotify returns an error, Spotirust explains what happened on the sign-in screen. After ten minutes without a response, close the old tab before trying again. Select **Resume sign-in** to reuse the current registration. You can also resume after losing connectivity or stopping after Save. Spotirust keeps an unconfirmed client ID only until you quit. **Start over** clears the current attempt and preserves any previously confirmed registration.

If Spotify refuses the account, check which account is signed in on the Spotify website. For a personal registration, switch to the Premium account that created it. Return to Spotirust and select **Resume sign-in** (or **Sign in with Spotify** for a saved registration). You can reuse the same registration. If Spotify says it doesn't recognize the client ID, copy the correct one from the dashboard.

To skip the assistant, choose **Set up manually**. Paste the app page URL or client ID. Never enter a client secret.

## Signing out on a shared PC

On startup, Spotirust restores the window position and size immediately. It waits for Spotify to confirm the account before restoring the last page, folder layout, table sorting, recent contexts, resume point and queue. A link you open during startup takes priority over the saved page. An active player takes priority over the saved queue.

The local session file includes the Spotify account ID. On the first launch after upgrading from a build that did not record this ID, expect to start on Home without the old queue or resume point. Spotirust cannot determine which listener owned them.

Signing out or switching accounts closes playlist drafts, dismisses old notifications and drops the previous track’s lyrics from memory. Signing out clears Spotirust's local resume point, recently played contexts, selected output, and saved and pending queue entries. The app drops late queue responses from the previous session. It does not send a command to clear a Spotify device's queue. Reconnecting to the same account without signing out keeps the local resume queue.

On explicit sign-out, Spotirust stops the current lyrics lookup and clears cached lyrics, Home, library, Liked Songs and playlist pages for all accounts in this Windows profile. The next sign-in can take longer while Spotify reloads those pages. Spotirust leaves unrecognized files in the Home, library, Liked Songs and lyrics folders alone. It skips linked folders and reports incomplete cleanup. If you see that warning, close other copies of Spotirust, check folder permissions and sign out again after your next sign-in.

The filter in **Liked Songs** stays with its page while you navigate back and forward. Each artist has a separate filter. Signing out or changing accounts clears those filters and the text editor's undo history. It also closes the command palette and discards any unfinished playlist selection or drag.

Spotirust saves up to 12 recent searches and the Spotify account ID in local settings. It shows them only after Spotify confirms the same account. Use the × beside a search to remove it. Signing out clears the search field and the list, cancels pending typing and schedules a settings update. Switching accounts also clears the list. Older lists without an account ID are hidden and cleared when Spotify confirms the account. These changes apply to Spotirust on this PC only.

Spotirust keeps up to 500 local plays per Spotify account. Signing out clears the in-memory list. The local file stays on this PC so the same account can load it again. The Recent tab also includes plays reported by Spotify.

1. To remove local plays, choose **Settings → Storage → Clear history** before signing out. Wait for **Play history cleared**. If the file cannot be saved, close other copies of Spotirust and try again. This clears only the current account's local list. It does not erase Spotify's own history. If the file cannot be read, Spotirust leaves it untouched and shows **Unavailable**.
2. Use **Clear artwork** and **Clear audio** in the same section if you also want to remove those caches.
3. Choose **Settings → Account → Sign out**. Spotirust requests removal of saved Spotify access and cached library, playlist, Home and Liked Songs data. Your browser may still be signed in to Spotify.
4. To revoke access at Spotify as well, open the [Spotify Apps page](https://www.spotify.com/account/apps/) and choose **Remove Access** for the registration you used. If you created the registration, look for the name you gave it. See [Spotify's instructions](https://support.spotify.com/us/article/spotify-on-other-apps/).

In the development build, a clear that finishes after sign-out or an account change can still trigger a general cleanup warning. It does not show the previous listener’s identity or tracks. If you left before confirmation, sign back in to the original account and check its local history. Clearing another account’s list will not help.

If Spotirust reports that it could not remove sign-in data, check that your Windows account can write to the app’s state directory. Revoke the registration on the Spotify Apps page and retry sign-out after restoring access.

Avoid redirecting cache folders through Windows junctions or symbolic links. Cleanup skips linked cache directories and can leave files behind if an account folder is locked. The playlist cache also refuses to append to files shared through hard links.

When the backend confirms sign-out, Spotirust queues an updated `session.json` immediately. Explicit sign-out also queues `settings.json`, even if the last search was already removed by hand. This skips the usual two-second interval between saves. The window stays responsive while the writer replaces the files. If either cleanup write reports a failure, Spotirust shows a warning. A locked legacy proxy password can also delay saving the settings until the password can be migrated safely. An interruption or a failed write can leave older values on disk.

A successful sign-out can still leave local plays, settings, the network proxy password, installed Soloist builds and diagnostic logs. The settings include the URIs of pinned items and the custom playlist order. These preferences belong to the Windows profile.

Sign-out leaves the following diagnostic files in the state directory. They have no scheduled deletion date. Review each file for personal information before sharing it.

| File | When it changes |
| --- | --- |
| `spotifast.log` | Each launch starts a new log. During a run, the log rolls over at 10 MiB. |
| `spotifast.1.log` | A rollover replaces this file with the full log. It can survive multiple launches. |
| `spotifast.previous.log` | The next launch normally moves the last run’s log here. If another process holds the file open, look for numbered copies such as `spotifast.previous.2.log`. |
| `panic.log` | A crash caught by the Rust panic handler can append an entry. Restarting the player keeps earlier entries. |

To remove old diagnostics, quit all copies of Spotirust, including the tray player. Delete only the log files listed above. The next launch creates a new log.

Spotirust removes recognized Soloist account directories, including their player logs, after stopping the player. It refuses to open or remove a redirected account directory. Unexpected entries can cause a removal warning.

Lyrics lookups can send the artist and track title to [LRCLIB](https://lrclib.net/), along with the album and duration when available. Spotirust caches lyrics locally. On sign-out the development build cancels the active lookup, then tries to remove recognized lyric cache entries for all accounts in this Windows profile. Locked files can remain. The app leaves unrecognized files and redirected directories alone. Removing access at Spotify does not delete local files.

Older builds used a shared `history.json` with no account identifier. Spotirust leaves this file in place and does not import it. **Clear history** does not change it. If you used an older build, keep a backup before removing that file from the state directory.

Separate files prevent history from appearing in the wrong account inside Spotirust. Anyone with access to the same Windows profile may still read those files. Use separate Windows accounts on a shared PC.

## Local-only playback

Choose **••• → Local only until exit** to block new commands to other Spotify Connect devices. Check the Windows audio output first. A TV connected over HDMI or Bluetooth can still be the PC's output. This setting does not change Windows audio, stop music already playing elsewhere or recall commands already sent.

Spotirust can control the built-in player and the paired Soloist on this PC. Soloist handles volume, play, pause and seeking over a local connection. If the player disconnects or cannot handle a request, Spotirust reports the failure and skips the Spotify fallback. Some playlist starts and queue edits are unavailable in this mode.

Select the menu item again to turn it off. Closing to the tray keeps it enabled until you quit.

## Browsing Home

Hover over a row to see its paging arrows. Select **Show all** to browse the available mixes, recommendations, recently played tracks or top artists in a grid. In a narrow window, select the heading instead. Use **Back** to return. The Recently played grid combines duplicate tracks in the history already loaded on Home.

On an artist page, select your liked songs to search that artist’s saved tracks, including collaborations. The results can grow as your library finishes loading.

## Album editions

On an artist page, select **Albums** or expand **Music** and choose **All**. The first row of popular releases follows Spotify’s ranking. The discography lists releases by date and keeps separate editions of the same album.

Spotify sometimes sends just one edition per release group. With a connected playback session, Spotirust checks the groups represented in the current selection and requests up to 40 missing editions in one batch. If the lookup times out, the original list stays available. Loading more catalog pages keeps editions already found. Some releases may be unavailable in your market.

## Recording credits

Open **Now Playing** and scroll to **Credits**, or choose **Credits** from the track menu in the panel. **Show all** expands the list. An artist’s name opens their page when Spotify supplies a link. A contributor can have several roles, including songwriter, producer and instrumentalist.

Spotirust asks Spotify for the current song’s credits only when you reach the card. If the session is unavailable or Spotify leaves out the list, you still see the artists and album from playback. Some roles may appear in the language supplied by Spotify.

## Likes, profiles and podcasts

After your library loads, Spotirust checks the latest saved track and the total count when you return to the window or open Liked Songs. Checks are at least five seconds apart. While Liked Songs is in focus it checks every 30 seconds. Spotify can take longer to report changes. A change deeper in the list that leaves the count and newest track unchanged needs a regular refresh.

Open your avatar menu and choose **Profile** to see your public playlists. If Spotify omits the list, Spotirust checks your library and shows only playlists you own that Spotify explicitly marks as public. Choose **Load more** to keep looking if the first few pages only contain private or followed playlists. The search box filters the cards already loaded. On large profiles, choose **Find more playlists** to expand the list. The total comes from Spotify and can change with each response. Your own profile can also show top artists and songs from Home. These personal charts are visible only to you.

Right-click a playlist on an artist page and choose **View owner’s profile**. Spotirust looks up a missing owner when you click and remembers the result until the artist data leaves memory. If a profile request loses its connection, Spotirust resumes from the same page once you are back online and viewing the profile. A failed refresh keeps your filter and the last available cards.

On **Home → Podcasts**, choose **Search** to find shows or **Episodes** for saved episodes. The page also shows followed podcasts and recent or unfinished episodes when available.

## Spotify links on Windows

At the end of a new installation, Setup asks whether to open Spotify links in Spotirust. Choose links only, links and startup, or keep your current settings. Closing the question leaves both settings alone. Updates in the same folder skip the question. Silent installs keep your settings unless you specify `/TASKS=spotifyproto` or `/TASKS=replacespotify`.

After you opt in, Setup registers the player and tries to register the optional web router. It opens Windows Settings once if a choice is still needed. Choose the app in Windows to confirm. The finish page has shortcuts to the individual settings. You can close Settings without changing your browser.

If links still open in another player, go to **Settings → Windows apps and links** in Spotirust. Select **Windows settings**, find **SPOTIFY** and choose **Spotirust**. Leave HTTP and HTTPS assigned to your browser unless you want the optional router below. Return to Spotirust to see the current player or choose **Check again**.

You can also enable links later with **Set as default**. The portable version offers this option after sign-in. If the registration is missing, choose **Add to Windows** to repair it.

Open **… → Settings → Windows apps and links** to check the current player or undo registration. Use the same copy of Spotirust that registered the protocol.

### Opening a link from Discord

**Spotirust Links** is an optional web link router included in the Windows installer. With routing enabled, a supported Spotify link from Discord or another desktop app goes straight to Spotirust. Steps for a new installation or an upgrade follow.

1. Choose either link option during installation. Use **Discord (HTTPS)** on the last page to reopen the router settings. For an existing installation, use **Settings → Windows apps and links** in Spotirust. If the router is missing, choose **Add Spotirust Links to Windows**.
2. Select **HTTPS** and choose **Spotirust** or **Spotirust Links**, depending on the name Windows shows. HTTP is optional. For direct `spotify:` links, select **SPOTIFY protocol** in Setup and choose **Spotirust** in Windows.
3. Try a playlist from Discord. If the Microsoft Store version of Spotify opens instead, choose **Apps for websites** in Setup or Spotirust. Under Spotify, turn off **open.spotify.com** only. Windows can send that domain to the Store app even when both HTTPS and SPOTIFY point to Spotirust. Leave **open-local.spotify.com** unchanged.
4. Retry the playlist and a regular website. The playlist should open in Spotirust without starting playback. The other site should open in your previous browser.

If you open a second copy, it shows the existing registration and lets you select it in Windows. Only the copy that registered the handler can remove it.

**Privacy and scope.** Windows sends every external URL for the selected protocols to Spotirust Links. The router checks the address locally before initializing the player. It passes other sites, sign-in pages and unsupported URLs directly to your previous browser as a single argument. It stores browser identifiers for HTTP and HTTPS separately. It does not store a browsing history. The browser may record visits as usual.

The router supports common desktop browsers including Chrome, Edge, Firefox, Brave and Vivaldi. Registration requires a supported browser for both protocols. If the previous browser fails to start, Spotirust asks before trying Edge. If neither browser can start, it offers to open Windows Default apps. Choose a browser for HTTP and HTTPS and click the link again. Unsupported pages such as an artist’s full discography stay in the browser. Choose your browser again in Windows before removing Spotirust or changing the browser used for forwarding. To register a different browser, remove Spotirust Links in the client and add it again after changing your defaults.

Links inside a browser or an app with its own browser may never reach Windows. The router cannot handle those clicks. No browser extension is installed.

**From an open browser tab**

1. Choose Spotirust as the SPOTIFY handler in Windows.
2. In Spotirust, open **Settings → Windows apps and links → Add a browser bookmark**. Drag the green button on the local setup page to your bookmarks bar.
3. On an open.spotify.com track, album, artist, playlist, profile, show or episode page, click the bookmark. Confirm the browser prompt if it appears. The bookmark sends the item ID and type to the Windows handler without tracking parameters. It does nothing on other domains.

Some browsers or site security settings can block bookmark scripts. In that case paste the address into Spotirust search. To remove the shortcut, delete the bookmark in your browser.

**Without routing**

Click the shared link in Discord. If Windows receives a `spotify:` link, it opens your chosen player directly. Spotirust brings its existing window to the front, including from the tray, or starts if it was closed. Opening a link leaves playback and the current device alone.

If you're signed out, Spotirust keeps the latest link in memory while you sign in. The prompt can name the type of page, such as a playlist or profile. It hides the account ID, share code and search terms. Canceling the browser step lets you retry without finding the link again. Select **Ignore link** to continue signing in without opening it. Quitting Spotirust also clears the link.

If a session ends or you switch accounts while Spotirust is looking up a link, the next account won't open that link automatically. Open the link again after signing in if you still want it.

Most shared links start with `https://open.spotify.com/` and open in your browser first. On a playlist page, look for **Open in desktop app** in the **…** menu beside the play button. The browser may ask for confirmation. [Windows requires the website owner to authorize a domain-specific association](https://learn.microsoft.com/en-us/windows/apps/develop/launch/web-to-app-linking).

If the page offers no desktop option, paste the link in Spotirust’s search box. Select **Open Spotify link** or press **Enter**. Chat formatting such as `<https://open.spotify.com/playlist/…>` or `[Mix](https://open.spotify.com/playlist/…)` works too. A short link waits for your click or Enter before the lookup starts. While the link opens, choose **Cancel** to keep the address in the box for another try. Editing the search box also stops the pending navigation. A lookup already sent may finish in the background.

Open a profile by clicking the owner name or avatar in a playlist header, or paste a profile link such as `https://open.spotify.com/user/spotify` into Search. Filter up to 100 public playlists by title. The filter only searches the loaded profile.

Paste one link at a time. When Search or Ctrl+K recognizes multiple Spotify links, it keeps the text for editing. Remove the extra links before pressing **Enter**.

Search links remember the selected category. For example, `https://open.spotify.com/search/AC%2FDC/tracks` opens **Songs** for **AC/DC**. A search link without a category opens **All**, even if your last search showed only albums.

Spotirust also recognizes embedded player URLs, older playlist links with a user name and `spotify:collection:tracks` for Liked Songs.

Short HTTPS links on `spotify.link`, `spotify.app.link` and `spoti.fi` require an online lookup. Spotirust sends the public share code without referral parameters or account tokens. If the destination cannot be verified, paste the full `open.spotify.com` address from the browser.

### Switching back

**Restore previous handler** undoes link registration and leaves startup alone. If you also changed startup during installation, you can restore both settings together.

If this copy still handles HTTP or HTTPS, choose **Choose a browser** during removal. The uninstaller lists the protocols still assigned to this copy and identifies the saved browsers when Windows can resolve their names. Select the browser for each listed protocol and return to the uninstaller. It checks again without requiring a restart. **Cancel** stops removal. **Uninstall anyway** can leave links without a working browser.

If prompted, restore the previous SPOTIFY player in Windows. If you turned off **open.spotify.com** for Spotify, use **Apps for websites** to turn it back on. Leave it off if that was your original preference. Spotirust does not change the Store app's switch itself. Before silent removal, review these choices manually. Silent mode skips all Settings prompts.

Uninstall removes the standard windowed or tray startup command for the copy being removed, including one enabled later in Settings. It restores saved settings where possible and preserves startup commands for other installations. If you manually selected Spotirust in Windows Default apps, switch back there. Spotirust leaves protected Windows choices intact.
