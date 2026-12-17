Spotirust · Optional developer tool for Chrome and Edge

The Windows app includes a built-in setup assistant. This separate helper
is available only in the source tree for testing personal registration
with your own Premium account.

1. Go to chrome://extensions or edge://extensions, enable developer mode,
   choose Load unpacked and select this RegistrationHelper folder.
2. Reload https://developer.spotify.com/dashboard, sign in on Spotify and
   select Create app.
3. Open Spotirust from Extensions and choose Fill in the form. Review the
   name, description and http://127.0.0.1:8989/login. The helper tries to
   press Add and select Web API. Check both before saving.
4. Review the terms, accept them if you agree and click Save.
5. On the new app page, reopen the helper and choose Copy Client ID.
   Return to Spotirust, choose Paste Client ID and sign in, and authorize
   on Spotify.
6. Remove the extension and restore your previous developer mode setting.

If the page changes, use the manual instructions. Copy either Client ID
or the app address ending in /dashboard/<ID> or /dashboard/<ID>/settings.
Never copy Client Secret. The helper is limited to the Dashboard. It does
not read passwords, cookies or clipboard contents, submit or accept terms.
