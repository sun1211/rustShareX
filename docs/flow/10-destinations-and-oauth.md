# 10 · Destinations and OAuth

Sources: `$ORIG/ShareX.UploadersLib/{UploaderFactory,UploadersConfig,UploadersConfigValidator,UploaderConfigurationClient}.cs`,
`BaseServices/*`, `OAuth/*`, `Presentation/DestinationSettings/*`, `Presentation/OAuth/*`,
`$ORIG/ShareX/Presentation/MainWindow/{MainMenuBuilder,MainWindowIntegration}.cs`.

Rebuild: `packages/core/src/features/uploaders/{registry,validate}.ts`, `features/uploaders/destinations/*`, `features/oauth/*`,
`services/{account-service,uploader-config-service,upload-service}.ts`, `packages/node/src/loopback-oauth-receiver.ts`,
`apps/desktop/src/main/{pipeline,test-uploads}.ts`, `features/app-menu/model.ts` (Debug menu).

## Sequence diagram

Account connect, paste-code / PIN / OAuth 1 flavours (§4b–§4d) and token use before upload (§4a step 5):

```mermaid
sequenceDiagram
    participant W as Destination settings window
    participant A as AccountService
    participant P as Provider module (imgur, onedrive, box, ...)
    participant B as Browser (ctx.openUrl)
    participant S as SettingsService (UploadersConfig)
    W->>A: start(member)
    alt no client id in settings or registrations
        A-->>W: ok false, "This build has no application key for this service yet."
    else
        A->>P: authorization URL (OneDrive: PKCE S256 proof key kept in memory)
        A->>B: open URL
        B-->>W: user copies code, PIN or verifier
        W->>A: complete(member, code)
        A->>P: exchange code, PIN or verifier for tokens
        alt provider refuses
            A-->>W: ok false, first requester error
        else
            A->>S: updateUploaders(member = tokens), saveSoon
            A-->>W: ok true
        end
    end
    Note over P: Upload time: ensureAuthorized, expired token refreshed, failure gives "Refreshing the access token failed."
```

Google loopback connect (§4a):

```mermaid
sequenceDiagram
    participant W as Destination settings window
    participant A as AccountService
    participant L as authorizeWithLoopback
    participant R as OAuthRedirectReceiver (node loopback server)
    participant B as Browser
    participant G as Google endpoints
    W->>A: connect(member)
    A->>L: authorizeWithLoopback(receiver, authorizationUrl, exchange)
    L->>R: start() on 127.0.0.1 random port
    L->>L: state = 32 random alphanumeric chars
    L->>B: open authorization URL with PKCE S256 challenge
    B->>R: redirect with code and state
    R-->>L: callback (shows result page)
    alt state differs
        L-->>A: failure state
    else no code
        L-->>A: failure denied
    else
        L->>G: exchange code with code_verifier
        G-->>A: tokens
        A->>A: store tokens, then store profile (GetUserInfo)
    end
    Note over R: 5 minute timeout gives failure timeout, cancel() gives cancelled
```

## 1. Services and factory

- Each destination is an `UploaderService<TEnum>` with `EnumValue`, `ServiceIdentifier` (= enum name, used by
  uploader filters), localized `ServiceName`, `CheckConfig(UploadersConfig)`, and a factory (`CreateUploader` /
  `CreateShortener` / `CreateSharer`).
- `UploaderFactory` builds dictionaries per kind: image, text, file, URL shortener, URL sharing services, plus
  "all generic uploader services" for filters.
- `UploadersConfigValidator.Validate(destination, config)` is used to hide unusable destinations (before-upload window,
  remote storage browser) and to warn in settings.
- Rebuild: ids are `<kind>:<Name>` (`UPLOADER_META` in `registry.ts`, because enum names collide across kinds); each definition has
  `checkConfig(config)` and `create(config, options)`; `validateDestination` (`validate.ts`) returns true for `FileUploader` redirects,
  false for unknown ids. `listDestinationChoices` (before-upload window) skips redirects and keeps only definitions whose `checkConfig`
  passes. `UploaderConfigService.view()` marks a destination page ready when one of its uploaders passes the validator.
  `UploadService.upload` on a failed `checkConfig` returns "<label> configuration is invalid or missing. Please check Destination
  settings window to configure it." and calls `requestDestinationSettings(id)` (opens the window at that page).

## 2. Destination selection

- Default task settings (and per-workflow overrides when `UseDefaultDestinations = false`): `ImageDestination`,
  `ImageFileDestination`, `TextDestination`, `TextFileDestination`, `FileDestination`, `URLShortenerDestination`,
  `URLSharingServiceDestination`.
- Main/tray **Destinations** menu: submenus per kind with radio items; for "File uploader" choices the nested file
  destination; per-workflow destinations in the task settings window.
- Overrides: `OverrideFTP` + `FTPIndex` (which FTP account), `OverrideCustomUploader` + `CustomUploaderIndex`.
  Rebuild: `UploadService.optionsFor` passes `ftpIndex` / `customUploaderIndex` to `definition.create` only when the override flag is on
  (`services/upload-service.ts`); the custom uploader index is clamped to the list (`pickItem`).
- Selected account indexes inside UploadersConfig: `FTPSelectedImage/Text/File`, `CustomImageUploaderSelected`, … .

## 3. Destination settings window

Navigation by kind (image / text / file / URL shortener / URL sharing / other), one page per service with its account
fields; OAuth "Connect / Disconnect / Refresh" for OAuth services; account lists for FTP (add/duplicate/remove/test,
protocol FTP/FTPS/SFTP, passive, certificate, key file + passphrase, sub-folder path pattern, HTTP home path, browser
protocol), S3 endpoint list + custom endpoint, Imgur albums, Pastebin login, etc. Opened from menus, from a failed
upload ("configuration invalid"), and from the remote storage browser.

## 4. OAuth flavours per provider

The original uses **four** authorization flavours (`Presentation/DestinationSettings/DestinationSettingsAccounts.cs`
picks the page UI per provider):

| Provider | Flavour | Redirect / how the code comes back | Refresh | Source |
|---|---|---|---|---|
| Google Drive, YouTube, Google Cloud Storage | OAuth 2 **loopback** (§4a), PKCE | `http://127.0.0.1:<port>/` | yes | `OAuth/GoogleOAuth2.cs`, `OAuthListener.cs` |
| OneDrive | OAuth 2 code + **PKCE S256**, **paste-code** (§4b) | `https://getsharex.com/callback/` (`Links.Callback`), user pastes the code | yes | `FileUploaders/OneDrive.cs:81-103` |
| Box | OAuth 2 code, **paste-code** (§4b) | redirect registered with the app (no `redirect_uri` sent); user pastes the code | yes | `FileUploaders/Box.cs:79-151` |
| Dropbox | OAuth 2 code, **paste-code**, `IOAuth2Basic` | app-registered redirect; user pastes the code | **no** (long-lived token) | `FileUploaders/Dropbox.cs` |
| GitHub Gist | OAuth 2 code, **paste-code**, `IOAuth2Basic` | `https://getsharex.com/callback/` | no | `TextUploaders/GitHubGist.cs:74` |
| bit.ly | OAuth 2 code, **paste-code**, `IOAuth2Basic` | `https://getsharex.com/callback/` | no | `URLShorteners/BitlyURLShortener.cs:76,87` |
| Imgur | OAuth 2 **PIN** grant (§4c) | `response_type=pin`; the user copies the PIN from Imgur | yes (refresh and retry on invalid token) | `ImageUploaders/Imgur.cs:94-111` |
| Flickr, Photobucket | **OAuth 1.0a** HMAC-SHA1 (§4d) | `oauth_callback = getsharex.com/callback/`; user pastes the verifier | n/a | `FlickrUploader.cs:69`, `Photobucket.cs`, `OAuth/OAuthManager.cs` |
| MEGA | e-mail + password login; 2FA code when the server answers −26 (`mfa`) | — | session id | `FileUploaders/Mega.cs:230-255,974` |
| Pastebin, puush, LobFile, Paste.ee | username/password or "get user key" | — | — | `DestinationSettingsAccounts.cs` |

Client ids and secrets come from `APIKeys/APIKeys.cs` (blank in the public source; injected at build). The callback
page `getsharex.com/callback/` is owned by the upstream project, so the rebuild needs its own registrations and its
own redirect handling (P5-04b).

**Status: not implemented yet (card P5-04b):** `CLIENT_REGISTRATIONS` (`features/oauth/registrations.ts`) holds empty ids/secrets for all
eleven OAuth accounts; a non-empty value in the settings file wins. Without one, `AccountService.start/connect` answers "This build has no
application key for this service yet." instead of opening the provider. The callback page defaults to `https://getsharex.com/callback/`
and can be replaced with `SHAREX_OAUTH_CALLBACK_URL` (https only; `setOAuthCallbackUrl`, `apps/desktop/src/main/pipeline.ts`).

Rebuild flavours (`AccountService.FLAVOURS`): `pin` Imgur; `code` Gist, Dropbox, Box, bit.ly; `pkce-code` OneDrive; `oauth1` Flickr,
Photobucket; `loopback` Google Drive, YouTube, Google Cloud Storage. `refresh(member)` exists for Imgur, Box, OneDrive and the Google
accounts only (matching the "Refresh" column). The window uses `start` → `complete(code)` for the paste-code flavours and `connect` for
loopback; `UploaderConfigService.disconnect` clears the token (OAuth 2 keeps client id/secret; OAuth 1 clears the token set).
Status: MEGA e-mail/password login and the other credential logins are service-specific actions (`destination-actions.ts`), not part of
`AccountService.FLAVOURS`; MEGA −26 is mapped to "MEGA requires a two-factor authentication code." and the `mfa` field is sent when a code
is given (`destinations/mega.ts`).

### 4a. OAuth 2 with loopback (`OAuthListener.ConnectAsync`)

1. Pick a random free port on `127.0.0.1`; `redirect_uri = http://127.0.0.1:<port>/`; random 32-char `state`.
2. Ask the service for the authorization URL (with PKCE `code_challenge` where supported: `OAuth2ProofKey`) and open
   it in the browser.
3. Listen for **one** request on the redirect URI; read `code` and `state`; reply with a small HTML page saying
   "invalid state", "authorization completed successfully" or "did not succeed".
   Rebuild: the receiver is the `OAuthRedirectReceiver` interface (`packages/node/src/loopback-oauth-receiver.ts`: `127.0.0.1`, port 0,
   favicon-type requests answered 204, one callback); `authorizeWithLoopback` compares the state and returns `state`, `denied`,
   `exchange`, `cancelled`, `no-url` or `timeout` (default 5 minutes, `cancel()` aborts). PKCE S256 is always sent for Google.
4. State matches and code present → exchange the code for tokens (`GetAccessToken`); store `OAuth2Info` (client id/
   secret, token, refresh token, expiry) in UploadersConfig (encrypted fields).
5. Before uploads: refresh expired tokens (`RefreshAccessToken`); failure → error suggesting reconnect.
   Rebuild (`ensureAuthorized`, `features/oauth/oauth2.ts`): not connected → "<Service> login is required."; expired token
   (`isTokenExpired`: no date or past `expireDate`; stored as now + `expires_in` − 10 s) → refresh; refresh failure → "Refreshing the
   access token failed."; an answer without a refresh token keeps the old one. Tokens are stored through `SettingsService` and the secret
   split keeps them out of the JSON.

### 4b. Paste-code (OneDrive, Box, Dropbox, Gist, bit.ly)

1. "Open authorization page" builds the authorization URL (OneDrive adds `code_challenge`/`S256` from
   `OAuth2ProofKey`) and opens it in the browser.
2. The provider redirects to the callback page, which shows the code; the user pastes it into the "Code" box and
   presses "Complete authorization" (`GetAccessTokenAsync(code)`).
3. Tokens stored as in §4a step 4. `IOAuth2Basic` providers (Dropbox, Gist, bit.ly) have no refresh; their token is
   used until revoked. Box and OneDrive refresh before upload.

### 4c. PIN (Imgur)

Same as §4b but the page shows a PIN (`response_type=pin`, `grant_type=pin`). Imgur also refreshes on an
"invalid token" upload error and retries once (`destinations/imgur.ts`: only for account type User, error text "The access token provided
is invalid."). A failed Imgur refresh flags the account `NeedsReauth` (see §4e).

### 4d. OAuth 1.0a (Flickr, Photobucket)

Request token (`oauth_callback`) → authorize page → user pastes the verifier → access token + secret, signed with
HMAC-SHA1 (`OAuthManager`). Consumer key and secret are part of the app registration.

### 4e. Imported tokens (rebuild)

Tokens imported from an existing installation (D10) were issued to the upstream client ids. Refresh with the
rebuild's ids fails, so imported OAuth accounts are marked `needs-reauth`, listed in the import report, and the
destination page shows "Reconnect" (P5-22).
Rebuild: `ImportService.findAccounts` flags every imported `OAuth2Info` that holds a token (`markNeedsReauth`, stored in `$extra`); a
successful Imgur refresh clears it (`clearNeedsReauth`). Only Imgur's upload path sets/clears the flag at refresh time in the code
reviewed; other providers just report "Refreshing the access token failed.".

## 5. Debug test uploads (main menu → Debug)

| Command | Action |
|---|---|
| Test image upload | upload the ShareX logo as an image (after-capture forced to upload only) |
| Test text upload | upload the text "Text upload test" |
| Test file upload | upload the logo with image destination = File uploader → default file destination |
| Test URL shortener | shorten the ShareX website URL |
| Test URL sharing | share the ShareX website URL |

Disabled when uploads are disabled.

Rebuild (`apps/desktop/src/main/test-uploads.ts`, `features/app-menu/model.ts`): the logo is the tray icon art drawn at 256 px; image
and file tests run `runImageTask` with `afterCaptureJob = UploadImageToHost` (file test: image destination `FileUploader` +
`imageFileDestination = fileDestination`), skipping the quick-task menu and after-capture window; text → `uploadText("Text upload test")`;
shortener/sharing → `shortenUrl` / `shareUrl("https://getsharex.com")`. Menu items are disabled with reason `upload-disabled`.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-10-01 | `CheckConfig` per service with empty/filled configs. | P5-01, P5-04 | P5-21 |
| FS-10-02 | OAuth loopback: correct state + code → tokens stored; wrong state → failure page and no tokens; timeout/cancel. | P5-01, P5-04 | P5-21 |
| FS-10-03 | Token refresh before upload; refresh failure error text. | P5-01, P5-04 | P5-21 |
| FS-10-04 | FTP override index and custom-uploader override index pick the right account. | P5-01, P5-04 | P5-21 |
| FS-10-05 | Before-upload window lists only valid destinations. | P5-01, P5-04 | P5-21 |
| FS-10-06 | Paste-code flow per provider (OneDrive with PKCE, Box, Dropbox, Gist, bit.ly): pasted code → token stored; wrong code → error. | P5-01, P5-04 | P5-21 |
| FS-10-07 | Imgur PIN flow; refresh and retry once on "invalid token". | P5-01, P5-04 | P5-21 |
| FS-10-08 | OAuth 1.0a signature base string and HMAC-SHA1 against a known vector; verifier exchange. | P5-01, P5-04 | P5-21 |
| FS-10-09 | MEGA login with 2FA prompt on error −26. | P5-01, P5-04 | P5-21 |
| FS-10-10 | Imported OAuth tokens marked `needs-reauth` and listed in the import report. | P5-01, P5-04 | P5-21 |
| FS-10-11 | Destination settings window: every page opens, account lists add/duplicate/remove/test, OAuth connect/disconnect (E2E against the mock server). | P5-01, P5-04 | P5-21 |
| FS-10-12 | Debug menu test uploads (image, text, file, shortener, sharing); disabled when uploads are disabled. | P5-01, P5-04 | P5-21 |
