# 09 · Custom uploader (`.sxcu`)

Sources: `$ORIG/ShareX.UploadersLib/CustomUploader/{CustomUploaderItem,CustomUploaderInput,ShareXSyntaxParser,ShareXCustomUploaderSyntaxParser}.cs`,
`CustomUploader/Functions/*`, `ImageUploaders/CustomImageUploader.cs`, `TextUploaders/CustomTextUploader.cs`,
`FileUploaders/CustomFileUploader.cs`, `URLShorteners/CustomURLShortener.cs`, `SharingServices/CustomURLSharingService.cs`,
`$ORIG/ShareX/TaskHelpers.cs` (`ImportCustomUploader`), `Presentation/CustomUploaderSettings/*`.

Rebuild: `packages/core/src/features/custom-uploader/*` (`import.ts`, `compat.ts`, `item.ts`, `functions.ts`, `syntax-parser.ts`,
`uploaders.ts`, `response.ts`, `sxcu.ts`, `secrets.ts`, `answers.ts`), `packages/core/src/services/custom-uploader-service.ts`
(`CustomUploaderService`), `packages/core/src/services/settings-service.ts` (secret split on save), `apps/desktop/src/main/intent-handlers.ts`
(opened `.sxcu`), `apps/cli/src/commands/sxcu.ts` (`sharex sxcu test`).

## Sequence diagram

Import of an opened `.sxcu` (§2):

```mermaid
sequenceDiagram
    participant Src as File open / CLI / drag-drop
    participant IH as desktop intent-handlers
    participant CUS as CustomUploaderService
    participant IMP as prepare/applyCustomUploaderImport
    participant SS as SettingsService
    participant UI as Confirmation dialog
    Src->>IH: sxcu file intent
    IH->>CUS: importOpened(file, ask)
    CUS->>IMP: prepareCustomUploaderImport(text, version)
    IMP->>IMP: decodeSxcu, checkBackwardCompatibility
    alt unsupported or invalid file
        IMP-->>CUS: ok false, message
        CUS-->>IH: status refused (error shown, nothing asked)
    else readable
        IMP-->>CUS: item, name, destination flags
        alt DestinationType None
            CUS->>UI: add this uploader? (Yes/No)
            UI-->>CUS: answer
            Note over CUS: only Yes adds, else cancelled
        else has destination flags
            CUS->>UI: set as active for ...? (Yes/No/Cancel)
            UI-->>CUS: answer
            Note over CUS: Cancel imports nothing, No adds only, Yes activates
        end
        CUS->>IMP: applyCustomUploaderImport(config, item, activate)
        IMP-->>CUS: uploaders config + default destination changes
        CUS->>SS: update uploaders (append to CustomUploadersList)
        opt activate
            CUS->>SS: updateApplication(defaultTaskSettings destinations), saveSoon
        end
        SS->>SS: on save: extractSecrets to SecureStore
    end
```

Upload through a custom uploader (§3, §6):

```mermaid
sequenceDiagram
    participant UP as Upload engine
    participant REG as uploader registry (customUploaderDefinitions)
    participant U as createCustom*Uploader
    participant IT as item.ts (getRequestUrl/getHeaders/getArguments/getData)
    participant SP as parseCustomTemplate (name parser + syntax parser)
    participant RQ as Requester (HttpClient)
    participant RS as tryParseResponse
    UP->>REG: create(config, options.customUploaderIndex)
    REG-->>UP: uploader for the selected (or overridden) index
    UP->>U: upload / shorten / share
    U->>IT: build URL, parameters, headers, arguments
    IT->>SP: templates (URL-encode filename/input in the URL)
    alt body not allowed for this destination
        U-->>UP: UnsupportedRequestFormatError
    else Multipart
        U->>RQ: sendFile(FileFormName) or sendMultipart(arguments)
    else Binary
        U->>RQ: sendText with file stream (MIME of file name)
    else FormURLEncoded / JSON / XML / None
        U->>RQ: sendUrlEncoded / sendText(getData) / sendText
    end
    RQ-->>U: response info
    U->>RS: tryParseResponse(item, result, response)
    alt 2xx
        RS->>SP: URL, ThumbnailURL, DeletionURL (empty URL: whole body)
    else failure
        RS->>SP: ErrorMessage becomes the first error
    end
    RS-->>UP: UploadResult
```

## 1. Model (JSON `.sxcu`)

| Field | Notes |
|---|---|
| `Version` | App version that wrote it; ≤ 12.3.1 unsupported |
| `Name` | Optional; defaults to the request URL host (`ToString()`); file name `<name>.sxcu` |
| `DestinationType` | Flags: `ImageUploader`, `TextUploader`, `FileUploader`, `URLShortener`, `URLSharingService` (`None` allowed) |
| `RequestMethod` | GET/POST/PUT/PATCH/DELETE (default POST) |
| `RequestURL` | Required (syntax-parsed, URL-encoding on for `{filename}`/`{input}`, prefix fixed) |
| `Parameters` | Query parameters (name-parser + syntax, no file read) |
| `Headers` | (name-parser + syntax) |
| `Body` | `None`, `MultipartFormData`, `FormURLEncoded`, `JSON`, `XML`, `Binary` |
| `Arguments` | Form fields for multipart/form-urlencoded |
| `FileFormName` | Required for multipart file uploads |
| `Data` | Body template for JSON/XML (values JSON/XML-encoded) |
| `URL`, `ThumbnailURL`, `DeletionURL`, `ErrorMessage` | Response mapping templates |

Serialization omits empty/default fields (`ShouldSerialize*`, `CustomUploaderItem.cs:45-83`), e.g. `Name` when it
equals the host name, `Arguments` only for multipart/form bodies, `Data` only for JSON/XML. The exact "written when"
condition of each field is in the settings reference (CustomUploaderItem section); the rebuild's `.sxcu` writer
follows it so the original accepts its files.

**Secrets in `.sxcu` (rebuild decision, P5-05):** header, argument and parameter values whose **name** matches
`Authorization`, `*token*`, `*key*`, `*secret*` or `*password*` (case-insensitive) are moved to the OS secret store on
import and replaced by a reference; they are re-inlined on `.sxcu` export after a warning that the file will contain
credentials. All other values stay in the JSON.

*Rebuild detail:* the move happens when the UploadersConfig is **saved** (`SettingsService` → `extractSecrets`, ids
`<uploaders scope>.custom.<index>.<group>.<name>`), not inside the import step; at load the values are re-inlined into the in-memory
items (`inlineSecrets`) so uploads send them, and a file that still holds plain credentials is re-saved once. Export uses the in-memory
(inline) values; `CustomUploaderService` exposes `hasSecrets` so the window shows the warning first (`features/custom-uploader/secrets.ts`).

## 2. Import flow (`TaskHelpers.ImportCustomUploader`) — file open, CLI `-CustomUploader`, drag-drop, settings import

1. Wait for UploadersConfig; deserialize.
   *Rebuild:* `CustomUploaderService.importOpened` runs steps 1 **and 4** first (`prepareCustomUploaderImport` =
   `decodeSxcu` + `checkBackwardCompatibility`); an unsupported/broken file returns `status: "refused"` with the message and
   nothing is asked (`features/custom-uploader/import.ts`, `services/custom-uploader-service.ts`). Deviation: the original asks
   before `CheckBackwardCompatibility`; the rebuild refuses first so the user is never asked about a file that cannot be added.
2. `DestinationType = None` → "Add custom uploader '<name>'?" Yes/No.
3. Else → "Set '<name>' as the active custom uploader for images/texts/files/urls?" Yes / No / Cancel (Cancel aborts;
   No adds without activating).
4. `CheckBackwardCompatibility()` (§7) — throws for unsupported versions (error shown).
5. Append to `CustomUploadersList`; if activating, for each destination flag set the selected index
   (`CustomImageUploaderSelected`, …) **and** switch the default task settings destination to the custom uploader
   (`ImageDestination.CustomImageUploader`, etc.); refresh menus and the custom uploader window.

## 3. Request building

- Image/text/file uploaders: input = `{ FileName, Input = "" }`; text uploader input text = the text; shortener/sharer
  input = the URL.
- Multipart: `SendRequestFile(url, stream, fileName, FileFormName, arguments, headers, method)`.
- Binary: body = the file stream, content type from the file name's MIME type.
- Text uploaders: JSON/XML/form bodies with `{input}` = text; shorteners/sharers similar with `{input}` = URL.
- Unsupported body for the destination → error "Unsupported request format: <body>" (`UnsupportedRequestFormatError`,
  `features/custom-uploader/uploaders.ts`).
- Image/file uploaders: only `MultipartFormData` and `Binary` are accepted; multipart without `FileFormName` throws
  "File form name must be configured." (`getFileFormName`); an empty `RequestURL` throws "Request URL must be configured."

**Body × destination kind** (`CustomImageUploader.cs:79-93`, `CustomFileUploader.cs:79-91`,
`CustomTextUploader.cs:80-125`, `CustomURLShortener.cs:78-100`, `CustomURLSharingService.cs:78-100`):

| Body | Image | File | Text | URL shortener | URL sharing |
|---|---|---|---|---|---|
| None | ✗ | ✗ | ✓ (query only) | ✓ | ✓ |
| MultipartFormData | ✓ (file part `FileFormName`) | ✓ | ✓ with `FileFormName` → text sent as a file part; **without** it → arguments only, no file part | ✓ (arguments) | ✓ (arguments) |
| FormURLEncoded | ✗ | ✗ | ✓ | ✓ | ✓ |
| JSON / XML (`Data`) | ✗ | ✗ | ✓ | ✓ | ✓ |
| Binary | ✓ | ✓ | ✓ (UTF-8 text) | ✗ | ✗ |

✗ → "Unsupported request format".

**`Data` body** (`GetData`, `CustomUploaderItem.cs:188-220`): the name parser runs first (`AllowFileRead = false`),
then only the literal `{input}` and `{filename}` are replaced (case-insensitive), JSON-escaped for a JSON body and
XML-escaped for an XML body. The full syntax (§4/§5) is **not** applied to `Data`.

**Query string in `RequestURL`** (`CheckRequestURL`, `:442-479`, run by `CheckBackwardCompatibility`): parameters in
the URL's query are moved into `Parameters` (existing keys win; value-less keys added with an empty value) and the
query is removed from `RequestURL`.

## 4. Syntax parser (`ShareXSyntaxParser`)

- Grammar: `{name}` or `{name:param1|param2|…}`; parameters are themselves parsed (nesting allowed); `\` escapes the
  next character (`\{`, `\}`, `\|`, `\\`); `}` or `|` outside a function ends the current scope.
- Function lookup is case-insensitive, with aliases; minimum parameter count checked; unknown function → error
  "Invalid function name: <name>". Empty name → error. Minimums in the rebuild (`functions.ts`): `header`, `json`, `xml`, `regex`,
  `select`, `outputbox`, `base64` ≥ 1; `random` ≥ 2.
- Before syntax parsing, templates that allow it run through the **name parser** (`%y`, `%ra{10}` …) with escape
  handling preserving `\`; `AllowNameParserFileRead = false` for parameters/headers/arguments.

## 5. Functions

| Function | Parameters | Result |
|---|---|---|
| `response` | — | response body text |
| `responseurl` | — | final response URL (after redirects) |
| `header:name` | header name | response header value |
| `json:path` / `json:input\|path` | JSONPath (`$.` prefix added if missing) | selected token as string |
| `xml:xpath` / `xml:input\|xpath` | XPath | first node value |
| `regex:pattern[\|group]` / `regex:input\|pattern\|group` | group by number or name | match or group value |
| `filename` | — | file name (URL-encoded when the parser is in URL mode) |
| `input` | — | input text/URL (URL-encoded in URL mode) |
| `random:a\|b\|c` | values | one at random |
| `select:a\|b\|c` | values | user picks one in a selection window |
| `inputbox:title\|default` (alias `prompt`) | title, default | user-typed text (input box) |
| `outputbox:title\|text` or `outputbox:text` | | shows the text in an output window; returns nothing |
| `base64:text` | | Base64 of UTF-8 text |

**Interactive functions in the CLI (rebuild, P10-01):** the CLI has no windows. `select`, `inputbox`/`prompt` are
answered from `--answer <function>:<n>=<value>` flags (n = occurrence index, 1-based) or, on a TTY, from a terminal
prompt (`createAnsweredPrompts`, `features/custom-uploader/answers.ts`; the command is `sharex sxcu test <file.sxcu>`,
`apps/cli/src/commands/sxcu.ts`, which runs the file in a sandbox with core's `CustomUploaderService.test`); with neither, the upload fails fast with "custom uploader needs an answer for {select} #1 (use --answer)".
`outputbox` prints its text to stdout. On desktop these open S-COM-05 (select), S-COM-02 (input) and S-COM-03
(output).

## 6. Response parsing (`ParseResponse`)

1. Store `ResponseInfo`; null body → "".
2. Parser in URL mode with the file name and response.
3. **Success** (2xx): URL = parsed `URL` template, or the whole body when `URL` is empty; if the template contains
   `{output:` and parses to empty → `IsURLExpected = false`; shorteners store it as `ShortenedURL`; parse
   `ThumbnailURL`, `DeletionURL`.
4. **Failure:** parsed `ErrorMessage` (if any) becomes the first error.
5. JSON parse errors → "Invalid JSON response from <host>" + exception; other errors → "Unable to parse response
   from <host>".

## 7. Backward compatibility (`CheckBackwardCompatibility`)

- Version empty or ≤ 12.3.1 → unsupported (throws; rebuild message "Unsupported custom uploader: <name>", returned as a
  `CompatResult` error instead of an exception).
- Request URL validated.
- ≤ 13.7.1: migrate the old `$…$` syntax in URL, parameters, headers, arguments, response templates to `{…}`;
  `Data`: `$input$` → `{input}`, `$filename$` → `{filename}`; set `Version` to current.

## 8. Settings window behaviours

List with add / remove / duplicate / move / import (file, clipboard JSON, URL) / export (`.sxcu`, clipboard),
per-destination "active" selection, editor for every field with key-value editors, test buttons per destination type
(test image/text/file upload, shorten, share) showing the parsed result and response, syntax help.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-09-01 | Parser: nesting, escapes, unknown function, min params, aliases, URL-mode encoding of filename/input only. | P5-05 | P5-21 |
| FS-09-02 | Each function, including `{output:...}` making the URL optional, `select`/`inputbox` via scripted interaction. | P5-05 | P5-21 |
| FS-09-03 | Body types × destination types (the matrix in §3, every ✓ and every ✗). | P5-05 | P5-21 |
| FS-09-04 | Image/file multipart without `FileFormName` → error; text multipart without it → arguments only. | P5-05 | P5-21 |
| FS-09-05 | `Data` body: name parser + literal `{input}`/`{filename}` with JSON/XML escaping; other `{…}` left as text. | P5-05 | P5-21 |
| FS-09-06 | `CheckRequestURL` moves the query string into `Parameters`. | P5-05 | P5-21 |
| FS-09-07 | `.sxcu` writer omits fields per `ShouldSerialize*`; a written file re-reads equal. | P5-05 | P5-21 |
| FS-09-08 | Secret header values go to the secret store on import and are re-inlined on export after the warning. | P5-05 | P5-21 |
| FS-09-09 | CLI: `--answer` supplies `select`/`inputbox`; missing answer fails fast; `outputbox` prints to stdout. | P5-05 | P5-21 |
| FS-09-10 | Custom uploader settings window (S-CU-01): list ops, every editor field, test per destination type, import/export, syntax help (S-CU-01a) — E2E. | P5-05 | P5-21 |
| FS-09-11 | Response: success with empty `URL` (body used), JSON error message mapping, invalid JSON message. | P5-05 | P5-21 |
| FS-09-12 | Migration of a ≤13.7.1 file; rejection of ≤12.3.1. | P5-05 | P5-21 |
| FS-09-13 | Import dialog outcomes (Yes/No/Cancel) and default destination switching. | P5-05 | P5-21 |
