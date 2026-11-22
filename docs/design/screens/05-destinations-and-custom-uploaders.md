# 05 · Destinations, custom uploaders, OAuth and upload-side dialogs

Behaviour: [`../../flow/10-destinations-and-oauth.md`](../../flow/10-destinations-and-oauth.md),
[`09-custom-uploader.md`](../../flow/09-custom-uploader.md), [`08-upload.md`](../../flow/08-upload.md). Entry format as in
[`01-app-shell.md`](01-app-shell.md).

---

## S-DEST-01 · Destination settings

- **Original:** `$ORIG/ShareX.UploadersLib/Presentation/DestinationSettings/{DestinationSettingsWindow.axaml(.cs),DestinationSettingsViewModel.cs,DestinationSettingsPageBuilder.cs,DestinationSettingsAccounts.cs,DestinationSettingsIntegration.cs}` · catalog [`DestinationSettingsWindow`](../catalog/DestinationSettingsWindow.md), [`DestinationSettingsViewModel`](../catalog/DestinationSettingsViewModel.md), [`DestinationSettingsPageBuilder`](../catalog/DestinationSettingsPageBuilder.md), [`DestinationSettingsAccounts`](../catalog/DestinationSettingsAccounts.md)
- **Opens from:** main nav "Destination settings…", tray, invalid-config error ("open destination settings at that service" → `NavigateTo(pageId)`), destination menus.
- **Window:** "ShareX - Destination settings", 1100 × 760, min 880 × 620, centred. Settings shell (S-SET pattern).
- **Purpose:** configure every built-in uploader's account and options (`UploadersConfig`).

**Navigation** (category → pages; selecting a category selects its first page):

| Category (id, icon) | Pages (id) |
|---|---|
| Image uploaders (`image-uploaders`, image) | Imgur, ImageShack, Flickr, Photobucket, Chevereto, vgy.me |
| Text uploaders (`text-uploaders`, file_text) | Pastebin, Paste.ee, GitHub Gist, uPaste, Hastebin, OneTimeSecret, Pastie, PrivateBin |
| File uploaders (`file-uploaders`, file_up) | FTP / FTPS / SFTP, Dropbox, OneDrive, Google Drive, puush, Box, MEGA, Amazon S3, Google Cloud Storage, Azure Storage, Backblaze B2, ownCloud / Nextcloud, Immich, MediaFire, Pushbullet, SendSpace, Hostr, Lambda, img.fish, LobFile, Pomf, Seafile, s-ul, Streamable, Plik, YouTube, Shared folder, Email |
| URL shorteners (`url-shorteners`, link_2) | bit.ly, YOURLS, Polr, Firebase Dynamic Links, Kutt, Zero Width Shortener |

(URL sharing services have no settings page; they are configured inline in menus or need no config.)

**Page anatomy** (built per page, in this order):

1. **Account card** (when the service has one) — variants:
   - *OAuth 2 (paste code / PIN)* — Imgur (PIN grant), GitHub Gist, Dropbox, OneDrive (PKCE), Box, bit.ly (flavours: flow 10 §4): "Status:" (Not configured / Logged in as…),
     [Open authorization page] → browser; "Authorization code:" box; [Complete authorization]; [Refresh token]; [Disconnect].
   - *Loopback OAuth* — Google Drive, YouTube, Google Cloud Storage: [Connect account] → S-DEST-02 waiting window; [Disconnect]; status.
   - *OAuth 1 with verification code* — Flickr, Photobucket: [Open authorization page], "Verification code:", [Complete authorization], [Disconnect].
   - *Username/password login* — ImageShack ([Log in], [Public profile], [My images]), Pastebin ([Log in], [Register]),
     MEGA ("Email", "Password", [Log in]/[Disconnect]; when the server asks for two-factor authentication (error −26), a
     "Two-factor code" prompt (S-COM-02) and the login is retried with `mfa`), puush and LobFile ("{0} account": "Email / username:", "Password:",
     "API key:" filled by [Log in]).
   - *Key* — Paste.ee ([Get user key]); Pushbullet ("Account and devices": "API key:", "Device:" combo, [Refresh devices]).
2. **Service-specific cards** — Imgur "Albums" ("Upload to album:" combo, "Status:" e.g. "Connect an Imgur account first",
   [Refresh albums]); Photobucket "Albums" ("Album path:", list, [Add path] [Remove] [Refresh]); OneDrive / Box / MEGA
   "Upload folder" (folder browser: "Selected folder:" (default "Root folder"), list or tree, [Refresh] [Open folder] [Back]
   [Root], "Browser status:" "Select Refresh to load folders"); Amazon S3 "Settings" (Access key ID + "…" opens the AWS IAM console,
   Secret access key ●, Endpoints preset combo, Endpoint, Region, Bucket + "…" opens the S3 console, Object prefix, ☐ Use
   custom CNAME + Custom domain, ☐ Use path style, live URL "Preview:") and "Advanced" (Storage class + "?" help link,
   ☐ Signed payload, ☐ Use multipart upload + Multipart concurrency, ☐ Set public ACL, "Remove file extension on:" ☐ Image
   ☐ Video ☐ Text);
   img.fish "Settings".
3. **List cards** — for list-typed members (e.g. FTP accounts, ownCloud/Seafile/YOURLS-style account lists): list box
   (150–230 px), details editor for the selected item (nested rows, preview row for URL previews), [Add] [Duplicate] [Remove].
4. **Settings card** — reflection over the page's remaining `UploadersConfig` members (prefix match): bool → check box,
   string → text (masked ● when the member is secret: Password/Secret/…Token/…APIKey/…AccessKey/encrypted), enum →
   combo with localized names, numbers → numeric box, string list → list editor; nested objects → their own card
   ("Edit {0}" for complex values). Label = member name formatted; description attribute → hint. **The field list of each
   page is the settings-reference section of the destination's class**, including the nested classes (Pastebin, Flickr,
   PrivateBin, Kutt, Chevereto, Pomf, Lambda, img.fish, LobFile, Pushbullet…); secret fields are those of the reference's
   "Secret (rebuild)" column.
5. If nothing else: card "Settings" with hint "This destination does not require additional configuration."
6. FTP and Amazon S3 pages end with [Remote Storage Browser…] (enabled only with a valid account) → S-DEST-07.

- **States:** account connected / not configured; OAuth in progress; list empty; remote browser disabled.
- **Rebuild notes:** keep page ids for deep links. Secrets go to `SecureStore` (X4); masked fields show "stored securely"
  placeholders. Dead services stay hidden per the live/dead audit (P5-01) but keep their config for import.
- **Links:** F-UP-24, destinations §9 of the inventory · P5-15, P5-04 · flow 10.

## S-DEST-02 · OAuth authorization (loopback listener)

- **Original:** `$ORIG/ShareX.UploadersLib/Presentation/OAuth/OAuthListenerWindow.axaml(.cs)` · catalog [`OAuthListenerWindow`](../catalog/OAuthListenerWindow.md)
- **Window:** "ShareX - Authorization", 500 wide, height to content, fixed.
- **Content:** "Waiting for authorization in your browser to complete...", indeterminate progress bar, [Cancel]. Closes on callback success/failure.
- **Links:** P5-04 · flow 10.

## S-DEST-03 · Send email

- **Original:** `$ORIG/ShareX.UploadersLib/Presentation/Email/EmailWindow.axaml(.cs)` · catalog [`EmailWindow`](../catalog/EmailWindow.md)
- **Opens from:** Email destination when "remember last address/ask" requires input.
- **Window:** "ShareX - Send email", 620 × 480, min 480 × 360.
- **Content:** "To email" (placeholder `name@example.com`), "Subject" ("Email subject"), "Message" (multi-line), [Send] [Cancel].
- **Links:** P5-12.

## S-DEST-04 · YouTube video options

- **Original:** `…/YouTube/YouTubeVideoOptionsWindow.axaml(.cs)` · catalog [`YouTubeVideoOptionsWindow`](../catalog/YouTubeVideoOptionsWindow.md)
- **Opens from:** YouTube upload when "show dialog" is on.
- **Window:** "ShareX - YouTube video options", 600 × 460, min 500 × 380.
- **Content:** "Title" ("Video title"), "Description" (multi-line), "Visibility" combo (Public / Unlisted / Private), [OK] [Cancel].
- **Links:** P5-12.

## S-DEST-05 · Upload response

- **Original:** `…/ResponseWindow.axaml(.cs)` · catalog [`ResponseWindow`](../catalog/ResponseWindow.md)
- **Opens from:** task context menu "Show response", custom uploader test results.
- **Window:** "ShareX - Response", 820 × 600, min 620 × 440.

| Part | Description |
|---|---|
| Header | server icon, "Upload response", summary "Inspect the URLs and response returned by the destination." / "The upload completed with an error." / "No response information is available." |
| Section list | "Result" (circle_check), "Response info" (info), "Response text" (code_xml) |
| Result panel | buttons Copy shortened URL, Copy URL, Open URL, Copy thumbnail URL, Copy deletion URL (each shown only when that value exists); read-only text: Shortened URL / URL / Thumbnail URL / Deletion URL / Error |
| Response info panel | [Copy response info] [Open response URL]; text with Status code, Response URL, Headers, Response text |
| Response text panel | [JSON format] [XML format] [Copy response]; status "Formatting failed."; editable mono text box |

- **Links:** F-TASK-27 · P5-17.

## S-DEST-06 · Select (custom uploader `{select:…}` prompt)

- **Original:** `…/ParserSelectWindow.axaml(.cs)` · catalog [`ParserSelectWindow`](../catalog/ParserSelectWindow.md)
- **Window:** "ShareX - Select", sizes to content (min 200 × 50), fixed, topmost.
- **Content:** columns of buttons, one per option of `{select:a|b|c}`; click returns the option. (`{inputbox:…}` uses S-COM InputBox, `{outputbox:…}` uses S-COM OutputBox.)
- **Links:** F-CU-* · P5-05 · flow 09.

## S-DEST-07 · Remote storage browser

- **Original:** `$ORIG/ShareX.Tools/Tools/RemoteStorageBrowser/{RemoteStorageBrowserWindow.axaml(.cs),RemoteStorageBrowserViewModel.cs}` · catalog [`RemoteStorageBrowserWindow`](../catalog/RemoteStorageBrowserWindow.md), [`RemoteStorageBrowserViewModel`](../catalog/RemoteStorageBrowserViewModel.md)
- **Opens from:** FTP / Amazon S3 destination pages.
- **Window:** "ShareX - Remote Storage Browser", 1000 × 650, min 760 × 480.

```
┌ Provider: [FTP: myserver ▾]                         [📁+ Create folder...] [⬆ Upload...] ┐
│ Location: [/public/images            ] [↑] [⟳]  [🔍 Search current folder...]           │
│ Name ▲                         Size        Modified                                        │
│ 📁 2024                                     2024-05-01 10:00                               │
│ 🖼 shot.png                    120 KB       2024-05-02 12:31                               │
│ (empty: 📂 This folder is empty. / No matching items.)   (drag over: ⬆ Drop files to upload) │
├ [progress] 3 file(s), 2 folder(s) • 1.2 MB total ───────────────────────────────────────────┤
```

| Control | Description |
|---|---|
| Provider combo | valid FTP/SFTP accounts and S3 (disabled while busy) |
| Toolbar | Create folder… (InputBox "Create folder", default "New folder"), Upload… (file picker "Select files to upload") |
| Location | read-only path, Up, Refresh, search box filtering the current folder |
| Column headers | Name / Size / Modified, click to sort, ▲/▼ indicator |
| List | icon, name, size, modified; double-click folder opens; context menu: Download… (save picker), Upload…, Create folder…, ─, Rename… (InputBox), Delete… (confirm "Delete the file “{0}”?" / "Delete the folder “{0}”?"; non-empty folder: "The folder “{0}” is not empty. Delete it and all of its contents? This action cannot be undone."), ─, View, Open URL, Copy URL |
| Drop overlay | "Drop files to upload to this folder" |
| Status bar | progress + status ("Loading...", "{0} file(s), {1} folder(s) • {2} total", "Downloaded “{0}”.", "Uploaded {0} file(s).", "Created folder “{0}”.", "Renamed “{0}” to “{1}”.", "Deleted “{0}”.", "The remote storage operation failed."); errors (e.g. "An item named “{0}” already exists in this folder.") via message box |

- **Links:** P5-20.

---

## S-CU-01 · Custom uploader settings

- **Original:** `$ORIG/ShareX/Presentation/CustomUploaderSettings/{CustomUploaderSettingsWindow.axaml(.cs),CustomUploaderSettingsViewModel.cs}`, `CustomUploaderKeyValueEditor.axaml(.cs)` · catalog [`CustomUploaderSettingsWindow`](../catalog/CustomUploaderSettingsWindow.md), [`CustomUploaderSettingsViewModel`](../catalog/CustomUploaderSettingsViewModel.md), [`CustomUploaderKeyValueEditor`](../catalog/CustomUploaderKeyValueEditor.md)
- **Opens from:** main nav "Custom uploader settings…", importing an `.sxcu` file (opens with it selected), destination menus.
- **Window:** "ShareX - Custom uploader settings", 1120 × 760, min 900 × 620. Changes apply immediately (status "Changes are applied immediately.").

```
┌ Uploader library  12 uploaders  (?) ─┬─ {} My host  · i.example.com ──────────────────────────────┐
│ [🔍 Search uploaders        ]        │ ┌ Overview │ Request │ Body │ Response │ Test ┐ (section tabs) │
│ [＋ New] [⬇ Import...]               │ │  section content (see table)                │                 │
│ {} My host        i.example.com      │ │                                             │                 │
│ {} Paste svc      paste.example      │ │                                             │                 │
│ …                                    │ │                                             │                 │
│ [⧉] [⬆] [🗑]   [Export all...] [Clear all...] [Update folder... (dev)]                │                 │
├──────────────────────────────────────┴──────────────────────────────────────────────────────────────┤
│ ✓ status message                                                                                     │
└──────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

| Area | Contents |
|---|---|
| Library header | "Uploader library", count "{0} uploader(s)" / "{0} of {1}" when filtered, help button "Custom uploader guide…" |
| Library tools | search "Search uploaders"; [New]; [Import…] (multi-file picker `*.sxcu`, "Imported {0} custom uploader(s).") |
| Library list | braces icon, title, host name; empty: "Create a custom uploader or import an .sxcu file." / "No uploaders match this search." |
| Library footer | Duplicate selected uploader, Export selected uploader… (validation: "Select a custom uploader to export.", "Request URL must be configured before exporting.", "At least one destination type must be selected before exporting."), Remove selected uploader; [Export all…] (folder picker); [Clear all…] (confirm "Remove all custom uploaders?"); [Update folder…] (developer mode only) |
| Editor header | title + host of the selected uploader; empty state "Select an uploader to edit" |
| Overview (layout_dashboard) | **Identity:** "Name" (placeholder "Uses the request host when left empty"). **Capabilities:** ☐ Image uploader ☐ Text uploader ☐ File uploader ☐ URL shortener ☐ URL sharing service. **Endpoint:** route icon + request URL summary |
| Request (send) | **Endpoint:** "Method" combo (GET, POST, PUT, PATCH, DELETE); "Request URL" (right-click → input variables). Key-value editors "Parameters" and "Headers" |
| Body (braces) | "Body type" combo (No body, Form data (multipart/form-data), Form URL encoded (application/x-www-form-urlencoded), JSON (application/json), XML (application/xml), Binary); multipart → key-value "Arguments" + "Uploaded file" card "File form name" + hint "The multipart field name used to send the uploaded file."; JSON/XML → "Request data" mono editor with [Beautify] [Minify (JSON)]; others → file_code icon + "This body type has no additional fields." |
| Response (reply) | "Result URL" + [Test URL syntax…]; "Thumbnail URL"; "Deletion URL"; "Error message" — all with right-click variable menus (response variables) |
| Test (flask_conical) | rows for Image uploader / Text uploader / File uploader / URL shortener / URL sharing service: icon, label, combo choosing which custom uploader is the active one for that type, [Test] (image test uploads the ShareX logo, text test asks via Text upload "ShareX text upload test", file test uploads a sample) → result in S-DEST-05; status "Testing {0}...", "Test completed.", "Test failed.", "Test cancelled." |
| Status bar | circle_check + status message (New/duplicated/removed/exported/imported messages) |

**Variable menus** (right-click insert): input — `{input}` Text or URL input, `{filename}` Uploaded file name,
`{random:input1|input2}` Random selection, `{select:input1|input2}` User selection, `{inputbox:title|default_value}` User
text input, `{base64:input}` Base64 encoding. Response — `{response}`, `{responseurl}` Response or redirection URL,
`{header:header_name}`, `{json:path}` JSONPath, `{xml:path}` XPath, `{regex:pattern|group}`, `{filename}`, `{random:…}`,
`{select:…}`, `{inputbox:…}`, `{outputbox:title|text}` Display output text, `{base64:input}`.

#### S-CU-01a · Test URL syntax overlay

 test_tube_2 icon, "Test URL syntax", close ✕; "Response text" (multi-line input),
"URL syntax" (expression), "Result" (read-only; "Error\r\n<message>" on failure), [Close]. Result updates live.

**Key-value editor component** (`CustomUploaderKeyValueEditor`): header text + ＋ Add button; rows of "Name" / "Value" text
boxes + 🗑 Remove; name box shows a validation tooltip (duplicate/empty) in error colour.

- **Rebuild notes:** same `.sxcu` format (P5-05). Export validation is core logic. Test uses the same engine as real uploads.
- **Links:** F-CU-01..18 · P5-16, P5-05 · flow 09.
