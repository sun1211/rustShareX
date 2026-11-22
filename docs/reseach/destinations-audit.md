# Destinations audit (P5-01, decision D9)

One row per original destination (78). **Status** is what the inventory and the research notes say; **unknown** rows must be probed against the real service by the owner before v1.0 (this build cannot be sure from the C# source alone), then flipped to live or dead in `packages/core/src/features/uploaders/registry.ts`. **Dead** destinations stay in the registry so imported settings keep working; the UI shows them disabled with the reason.

Platform columns: W = web (browser; only `corsSafe` endpoints work without a relay, D12), M = mobile, C = desktop/CLI. `needs` is the platform feature the destination requires; every destination needs `upload.http` unless noted.

| ID | Destination | Kind | Status | Plan card | Needs | Notes |
|---|---|---|---|---|---|---|
| F-DST-001 | `image:Imgur` | Image | live | P5-06 | upload.http | live (verify); PIN OAuth |
| F-DST-002 | `image:ImageShack` | Image | unknown | P5-06 | upload.http | D9 candidate |
| F-DST-003 | `image:Flickr` | Image | live | P5-06 | upload.http | live (verify); OAuth 1 |
| F-DST-004 | `image:Photobucket` | Image | unknown | P5-06 | upload.http | D9 candidate; OAuth 1 |
| F-DST-005 | `image:Chevereto` | Image | live | P5-06 | upload.http | live (self-hosted) |
| F-DST-006 | `image:Vgyme` | Image | live | P5-06 | upload.http | live (verify) |
| F-DST-007 | `image:CustomImageUploader` | Image | live | P5-05 | upload.http | live |
| F-DST-008 | `image:FileUploader` | Image | live | P5-02 | upload.http | n/a |
| F-DST-009 | `text:Pastebin` | Text | live | P5-07 | upload.http | live (verify) |
| F-DST-010 | `text:Paste2` | Text | unknown | P5-07 | upload.http | D9 candidate |
| F-DST-011 | `text:Slexy` | Text | unknown | P5-07 | upload.http | D9 candidate |
| F-DST-012 | `text:Paste_ee` | Text | live | P5-07 | upload.http | live (verify) |
| F-DST-013 | `text:Gist` | Text | live | P5-07 | upload.http | live (verify); paste-code OAuth |
| F-DST-014 | `text:Upaste` | Text | unknown | P5-07 | upload.http | D9 candidate |
| F-DST-015 | `text:Hastebin` | Text | unknown | P5-07 | upload.http | probe (token now required on hastebin.com) |
| F-DST-016 | `text:OneTimeSecret` | Text | live | P5-07 | upload.http | live (verify) |
| F-DST-017 | `text:Pastie` | Text | unknown | P5-07 | upload.http | D9 candidate |
| F-DST-018 | `text:PrivateBin` | Text | live | P5-07 | upload.http | live (self-hosted) |
| F-DST-019 | `text:CustomTextUploader` | Text | live | P5-05 | upload.http | live |
| F-DST-020 | `text:FileUploader` | Text | live | P5-02 | upload.http | n/a |
| F-DST-021 | `file:Dropbox` | File | live | P5-08 | upload.http | live (verify); paste-code OAuth |
| F-DST-022 | `file:FTP` | File | live | P5-11 | upload.ftp, upload.sftp | live (user server); desktop/CLI |
| F-DST-023 | `file:OneDrive` | File | live | P5-08 | upload.http | live (verify); paste-code + PKCE |
| F-DST-024 | `file:GoogleDrive` | File | live | P5-08 | upload.http | live (verify); loopback OAuth |
| F-DST-025 | `file:Puush` | File | unknown | P5-10b | upload.http | probe |
| F-DST-026 | `file:Box` | File | live | P5-08 | upload.http | live (verify); paste-code OAuth |
| F-DST-027 | `file:Mega` | File | live | P5-10b | upload.http | live (verify); 2FA |
| F-DST-028 | `file:AmazonS3` | File | live | P5-09 | upload.http | live |
| F-DST-029 | `file:GoogleCloudStorage` | File | live | P5-09 | upload.http | live (verify); loopback OAuth |
| F-DST-030 | `file:AzureStorage` | File | live | P5-09 | upload.http | live |
| F-DST-031 | `file:BackblazeB2` | File | live | P5-09 | upload.http | live |
| F-DST-032 | `file:OwnCloud` | File | live | P5-10a | upload.http | live (self-hosted) |
| F-DST-033 | `file:Immich` | File | live | P5-10a | upload.http | live (self-hosted) |
| F-DST-034 | `file:MediaFire` | File | unknown | P5-10b | upload.http | probe |
| F-DST-035 | `file:Pushbullet` | File | live | P5-10b | upload.http | live (verify) |
| F-DST-036 | `file:SendSpace` | File | unknown | P5-10b | upload.http | probe |
| F-DST-037 | `file:Localhostr` | File | unknown | P5-10b | upload.http | D9 candidate |
| F-DST-038 | `file:Lambda` | File | unknown | P5-10a | upload.http | probe |
| F-DST-039 | `file:ImgFish` | File | unknown | P5-10a | upload.http | probe |
| F-DST-040 | `file:Pomf` | File | live | P5-10a | upload.http | live (user host) |
| F-DST-041 | `file:Uguu` | File | unknown | P5-10a | upload.http | probe |
| F-DST-042 | `file:Seafile` | File | live | P5-10a | upload.http | live (self-hosted) |
| F-DST-043 | `file:Streamable` | File | unknown | P5-10a | upload.http | probe |
| F-DST-044 | `file:Sul` | File | live | P5-10a | upload.http | live (verify) |
| F-DST-045 | `file:Lithiio` | File | unknown | P5-10a | upload.http | probe |
| F-DST-046 | `file:Transfersh` | File | unknown | P5-10a | upload.http | probe |
| F-DST-047 | `file:Plik` | File | live | P5-10a | upload.http | live (self-hosted) |
| F-DST-048 | `file:YouTube` | File | live | P5-12 | upload.http | live (verify); loopback OAuth |
| F-DST-049 | `file:SharedFolder` | File | live | P5-12 | fs.write-path | live; desktop/CLI (`fs.write-path`) |
| F-DST-050 | `file:Email` | File | live | P5-12 | upload.smtp | live; SMTP, desktop/CLI |
| F-DST-051 | `file:CustomFileUploader` | File | live | P5-05 | upload.http | live |
| F-DST-052 | `shortener:BITLY` | Shortener | live | P5-13 | upload.http | live (verify); paste-code OAuth |
| F-DST-053 | `shortener:ISGD` | Shortener | live | P5-13 | upload.http | live (verify) |
| F-DST-054 | `shortener:VGD` | Shortener | live | P5-13 | upload.http | live (verify) |
| F-DST-055 | `shortener:TINYURL` | Shortener | live | P5-13 | upload.http | live (verify) |
| F-DST-056 | `shortener:TURL` | Shortener | unknown | P5-13 | upload.http | D9 candidate |
| F-DST-057 | `shortener:YOURLS` | Shortener | live | P5-13 | upload.http | live (self-hosted) |
| F-DST-058 | `shortener:QRnet` | Shortener | unknown | P5-13 | upload.http | D9 candidate |
| F-DST-059 | `shortener:VURL` | Shortener | unknown | P5-13 | upload.http | D9 candidate |
| F-DST-060 | `shortener:TwoGP` | Shortener | unknown | P5-13 | upload.http | D9 candidate |
| F-DST-061 | `shortener:Polr` | Shortener | live | P5-13 | upload.http | live (self-hosted) |
| F-DST-062 | `shortener:FirebaseDynamicLinks` | Shortener | dead | P5-13 | upload.http | D9 (service shut down) |
| F-DST-063 | `shortener:Kutt` | Shortener | live | P5-13 | upload.http | live (self-hosted) |
| F-DST-064 | `shortener:ZeroWidthShortener` | Shortener | live | P5-13 | upload.http | live (verify) |
| F-DST-065 | `shortener:CustomURLShortener` | Shortener | live | P5-05 | upload.http | live |
| F-DST-066 | `sharing:Email` | Sharing | live | P5-14 | upload.smtp | live; SMTP (mailto on web/mobile) |
| F-DST-067 | `sharing:Facebook` | Sharing | live | P5-14 | upload.http | live (verify) |
| F-DST-068 | `sharing:Reddit` | Sharing | live | P5-14 | upload.http | live (verify) |
| F-DST-069 | `sharing:Pinterest` | Sharing | live | P5-14 | upload.http | live (verify) |
| F-DST-070 | `sharing:Tumblr` | Sharing | live | P5-14 | upload.http | live (verify) |
| F-DST-071 | `sharing:LinkedIn` | Sharing | live | P5-14 | upload.http | live (verify) |
| F-DST-072 | `sharing:StumbleUpon` | Sharing | dead | P5-14 | upload.http | D9 (dead) |
| F-DST-073 | `sharing:Delicious` | Sharing | dead | P5-14 | upload.http | D9 (dead) |
| F-DST-074 | `sharing:VK` | Sharing | live | P5-14 | upload.http | live (verify) |
| F-DST-075 | `sharing:Pushbullet` | Sharing | live | P5-14 | upload.http | live (verify) |
| F-DST-076 | `sharing:GoogleImageSearch` | Sharing | live | P5-14 | upload.http | live (verify) |
| F-DST-077 | `sharing:BingVisualSearch` | Sharing | live | P5-14 | upload.http | live (verify) |
| F-DST-078 | `sharing:CustomURLSharingService` | Sharing | live | P5-05 | upload.http | live |

## Owner decisions open

- Every **unknown** row: probe the endpoint (anonymous request, service status page) and record the result and date here.
- Firebase Dynamic Links (shut down by Google in 2025), StumbleUpon and Delicious: confirm they stay as disabled, import-only entries.
- Hastebin: hastebin.com requires a token now; confirm the default custom domain behaviour.
- `corsSafe` is false for every row until a destination card proves the endpoint answers a browser preflight (needed for the web app, phase 8, deferred).

Out of scope (D11): the 11 orphan legacy classes with no enum value (`Copy`, `DropIO`, `FileBin`, `FileSonic`, `ShareCX`, `ImageBin`, `Img1Uploader`, `ImmioUploader`, `UploadScreenshot`, `Pastebin_ca`, `NlcmURLShortener`).
