//! `$TS` `uploaders/framework.test.ts` ported: registry, filters, errors, progress and configuration validation.
//!
//! The request-helper cases of that file (query strings, requester, multipart bodies) belong to `sx-http-codec` and the
//! platform `Network` trait and are not part of this crate (see the R7-02 handoff).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod framework {
    use sx_contracts::capabilities::PlatformFeature as F;
    use sx_uploaders::errors::{UploadErrorKind, UploaderErrors, describe_upload_error, error_for_status};
    use sx_uploaders::file_types::{
        extension_of, file_name_without_extension, is_image_file_name, is_text_file_name, is_video_file_name,
    };
    use sx_uploaders::filters::{
        UploaderFilter, format_filter_extensions, is_valid_filter, match_uploader_filter,
        parse_filter_extensions,
    };
    use sx_uploaders::progress::UploadProgress;
    use sx_uploaders::registry::{
        Registry, RegistryError, UPLOADER_META, UploaderStatus, resolve_filter_destination, uploader_meta,
        uploaders_of_kind,
    };
    use sx_uploaders::types::{
        ConfigSource, Destination, MapConfig, Operation, OperationResult, PlanError, ResponseInfo,
        UploadInput, UploadResult, UploaderKind,
    };
    use sx_uploaders::validate::{
        FtpAccount, FtpProtocol, is_valid_remote_storage_account, validate_destination,
    };

    /// A destination with a fixed id whose settings check reads `vgymeUserKey`.
    struct Fake {
        id: &'static str,
    }

    impl Destination for Fake {
        fn id(&self) -> &str {
            self.id
        }

        fn check_config(&self, config: &dyn ConfigSource) -> bool {
            // The setting must be present and non-empty
            config.text("vgymeUserKey").is_some_and(|key| !key.is_empty())
        }

        fn plan(
            &self,
            input: &UploadInput<'_>,
            _config: &dyn ConfigSource,
        ) -> Result<Vec<Operation>, PlanError> {
            // A file is sent as one request; anything else is not what this fake uploads
            match input {
                UploadInput::File { file_name, .. } => {
                    Ok(vec![Operation::Http(sx_http_codec::HttpRequest::new(
                        sx_http_codec::HttpMethod::Post,
                        format!("https://h/{file_name}"),
                    ))])
                }
                UploadInput::Url(_) => Err(PlanError::Unsupported("url".to_owned())),
            }
        }

        fn map_results(&self, results: &[OperationResult]) -> UploadResult {
            let mut result = UploadResult::new();
            // The first HTTP answer decides success
            if let Some(OperationResult::Http(response)) = results.first() {
                result.is_success = response.is_success();
                result.response = Some(response.text());
            }
            result
        }
    }

    fn ids_of(kind: UploaderKind) -> usize {
        uploaders_of_kind(kind).count()
    }

    /// Covers: [F-UP-22][F-CU-17][S-DEST-01]
    #[test]
    fn framework_registry_lists_78_destinations_by_kind_with_unique_ids() {
        // Counts per kind (image 8, text 12, file 31, shortener 14, sharing 13)
        let counts: Vec<usize> = UploaderKind::ALL.iter().map(|k| ids_of(*k)).collect();
        assert_eq!(counts, [8, 12, 31, 14, 13]);
        // No repeated id
        let mut ids: Vec<&str> = UPLOADER_META.iter().map(|m| m.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!((UPLOADER_META.len(), ids.len()), (78, 78));
        // The names that collide across kinds are told apart by the kind
        let emails: Vec<&str> = UPLOADER_META
            .iter()
            .filter(|m| m.name == "Email")
            .map(|m| m.id)
            .collect();
        assert_eq!(emails, ["file:Email", "sharing:Email"]);
        let pushes: Vec<&str> = UPLOADER_META
            .iter()
            .filter(|m| m.name == "Pushbullet")
            .map(|m| m.id)
            .collect();
        assert_eq!(pushes, ["file:Pushbullet", "sharing:Pushbullet"]);
        // Every id is `<kind>:<name>` and every inventory id is F-DST-001..078 in order
        for (index, meta) in UPLOADER_META.iter().enumerate() {
            assert_eq!(meta.id, format!("{}:{}", meta.kind.name(), meta.name));
            assert_eq!(meta.feature, format!("F-DST-{:03}", index + 1));
        }
    }

    /// Covers: [F-UP-22][F-CU-17][S-DEST-01]
    #[test]
    fn framework_registry_carries_the_audit_status_and_platform_needs() {
        let status = |id: &str| uploader_meta(id).map(|m| m.status);
        // Dead services and a live one
        assert_eq!(
            [
                status("sharing:StumbleUpon"),
                status("shortener:FirebaseDynamicLinks"),
                status("image:Imgur")
            ],
            [
                Some(UploaderStatus::Dead),
                Some(UploaderStatus::Dead),
                Some(UploaderStatus::Live)
            ]
        );
        let needs = |id: &str| uploader_meta(id).map(|m| m.needs);
        // FTP, email, shared folder and plain HTTP needs
        assert_eq!(needs("file:FTP"), Some(&[F::UploadFtp, F::UploadSftp][..]));
        assert_eq!(needs("file:Email"), Some(&[F::UploadSmtp][..]));
        assert_eq!(needs("file:SharedFolder"), Some(&[F::FsWritePath][..]));
        assert_eq!(needs("image:Imgur"), Some(&[F::UploadHttp][..]));
        // The redirects and the custom uploaders
        let redirects: Vec<&str> = UPLOADER_META
            .iter()
            .filter(|m| m.redirect)
            .map(|m| m.id)
            .collect();
        assert_eq!(redirects, ["image:FileUploader", "text:FileUploader"]);
        assert_eq!(UPLOADER_META.iter().filter(|m| m.custom).count(), 5);
        // The audit totals: 7 dead/unknown splits are data, so pin the dead ones exactly
        let dead: Vec<&str> = UPLOADER_META
            .iter()
            .filter(|m| m.status == UploaderStatus::Dead)
            .map(|m| m.id)
            .collect();
        assert_eq!(
            dead,
            [
                "shortener:FirebaseDynamicLinks",
                "sharing:StumbleUpon",
                "sharing:Delicious"
            ]
        );
    }

    /// Covers: [F-UP-22][F-CU-17][S-DEST-01]
    #[test]
    fn framework_registry_registers_once_for_a_known_id_and_reports_what_is_missing() {
        let mut registry = Registry::new();
        registry.register(Box::new(Fake { id: "image:Imgur" })).unwrap();
        // A second implementation of one id is a wiring bug
        assert_eq!(
            registry.register(Box::new(Fake { id: "image:Imgur" })),
            Err(RegistryError::AlreadyRegistered("image:Imgur".to_owned()))
        );
        // An id the audit does not list would never be offered
        assert_eq!(
            registry.register(Box::new(Fake { id: "image:Nope" })),
            Err(RegistryError::UnknownDestination("image:Nope".to_owned()))
        );
        assert!(registry.get("image:Imgur").is_some());
        assert!(registry.get("image:Vgyme").is_none());
        // 78 destinations minus the two FileUploader redirects minus the registered one
        let missing = registry.missing();
        assert_eq!(missing.len(), 75);
        assert!(!missing.contains(&"image:Imgur"));
        assert!(!missing.contains(&"image:FileUploader"));
    }

    /// Covers: [FS-08-10]
    #[test]
    fn framework_filters_name_the_destination_by_enum_name_among_image_text_and_file() {
        let id = |name: &str| resolve_filter_destination(Some(name)).map(|m| m.id);
        // Pastebin (text), dropbox in lower case, a shortener name, an empty name, none at all
        assert_eq!(id("Pastebin"), Some("text:Pastebin"));
        assert_eq!(id("dropbox"), Some("file:Dropbox"));
        assert_eq!(id("BITLY"), None);
        assert_eq!(id(""), None);
        assert_eq!(resolve_filter_destination(None), None);
        // "Email" names both a file host and a sharing service; a filter only ever means the file host
        assert_eq!(id("Email"), Some("file:Email"));
        // The FileUploader redirect is never the answer
        assert_eq!(id("FileUploader"), None);
    }

    /// Covers: [FS-08-10]
    #[test]
    fn framework_filters_match_extensions_without_dots_or_case() {
        let filter = UploaderFilter {
            uploader: "Dropbox".to_owned(),
            extensions: vec![".PNG".to_owned(), "gif".to_owned()],
        };
        // Dots and case are ignored; no extension or another one never matches
        assert!(is_valid_filter(&filter, "a.png"));
        assert!(is_valid_filter(&filter, "a.GIF"));
        assert!(!is_valid_filter(&filter, "a.txt"));
        assert!(!is_valid_filter(&filter, "noext"));
        // A dot inside a folder name is not an extension
        assert!(!is_valid_filter(&filter, "dir.png/file"));
        assert!(!is_valid_filter(&filter, "trailing."));
        // The first filter that matches and names a known destination wins
        let unknown = UploaderFilter {
            uploader: "Nope".to_owned(),
            extensions: vec!["png".to_owned()],
        };
        let filters = [unknown, filter];
        let hit = match_uploader_filter(&filters, "x.png").unwrap();
        assert_eq!(hit.1.id, "file:Dropbox");
        assert_eq!(hit.0.uploader, "Dropbox");
        assert!(match_uploader_filter(&filters, "x.txt").is_none());
        // The extension text codec drops blanks and joins with ", "
        assert_eq!(parse_filter_extensions("png, jpg ,,gif"), ["png", "jpg", "gif"]);
        let two = UploaderFilter {
            uploader: String::new(),
            extensions: vec!["png".to_owned(), "jpg".to_owned()],
        };
        assert_eq!(format_filter_extensions(&two), "png, jpg");
    }

    fn response(status: u16, headers: &[(&str, &str)]) -> (u16, Vec<(String, String)>) {
        (
            status,
            headers
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        )
    }

    /// Covers: [F-UP-12][F-UP-14]
    #[test]
    fn framework_errors_map_statuses_to_typed_errors_and_keep_retry_after() {
        let kind = |status: u16, headers: &[(&str, &str)]| {
            let (s, h) = response(status, headers);
            error_for_status("file:Dropbox", s, &h, "m")
        };
        // Credentials refused
        assert!(matches!(kind(401, &[]), UploadErrorKind::Auth { .. }));
        assert!(matches!(kind(403, &[]), UploadErrorKind::Auth { .. }));
        // No room left
        for status in [402, 413, 507] {
            assert!(
                matches!(kind(status, &[]), UploadErrorKind::Quota { .. }),
                "{status}"
            );
        }
        // 429 keeps Retry-After in any header case, or none
        assert_eq!(
            kind(429, &[("retry-after", "30")]),
            UploadErrorKind::RateLimit {
                message: "m".to_owned(),
                retry_after_seconds: Some(30.0)
            }
        );
        assert_eq!(
            kind(429, &[("Retry-After", "7")]),
            UploadErrorKind::RateLimit {
                message: "m".to_owned(),
                retry_after_seconds: Some(7.0)
            }
        );
        assert_eq!(
            kind(429, &[]),
            UploadErrorKind::RateLimit {
                message: "m".to_owned(),
                retry_after_seconds: None
            }
        );
        // A date-valued Retry-After is not a number of seconds
        assert_eq!(
            kind(429, &[("Retry-After", "Wed, 21 Oct 2015 07:28:00 GMT")]),
            UploadErrorKind::RateLimit {
                message: "m".to_owned(),
                retry_after_seconds: None
            }
        );
        // Everything else is an upload error with the destination and status
        assert_eq!(
            kind(500, &[]),
            UploadErrorKind::Upload {
                destination: "file:Dropbox".to_owned(),
                message: "m".to_owned(),
                status: 500
            }
        );
    }

    /// Covers: [F-UP-12][F-UP-14]
    #[test]
    fn framework_errors_list_adds_adds_first_merges_and_joins_with_a_blank_line() {
        let mut errors = UploaderErrors::new();
        errors.add("b", None);
        errors.add_first("a", None);
        let mut other = UploaderErrors::new();
        other.add("c", Some("Other"));
        errors.add_all(&other);
        assert_eq!(errors.count(), 3);
        assert_eq!(errors.to_text(), "a\n\nb\n\nc");
        // The title defaults to "Error" and an explicit one is kept
        assert_eq!(errors.list().first().map(|e| e.title.as_str()), Some("Error"));
        assert_eq!(errors.list().last().map(|e| e.title.as_str()), Some("Other"));
        // An empty list has no text
        assert_eq!(UploaderErrors::new().to_text(), "");
    }

    /// Covers: [F-UP-12][F-UP-14]
    #[test]
    fn framework_errors_text_carries_url_status_headers_and_body() {
        let info = ResponseInfo {
            status_code: 500,
            status_description: "Internal Server Error".to_owned(),
            is_success: false,
            response_url: "https://h/redirected".to_owned(),
            headers: vec![("X-A".to_owned(), "1".to_owned())],
            response_text: "boom".to_owned(),
        };
        let text = describe_upload_error("bad", "https://h/x", Some(&info));
        assert_eq!(
            text,
            "Error message:\nbad\n\nRequest URL:\nhttps://h/x\n\nStatus code:\n(500) Internal Server Error\n\nResponse URL:\nhttps://h/redirected\n\nHeaders:\nX-A: 1\n\nResponse text:\nboom"
        );
        // Without a request URL or response only the message remains
        assert_eq!(describe_upload_error("bad", "", None), "Error message:\nbad");
        // A response from the same URL and without headers skips those blocks
        let same = ResponseInfo {
            response_url: "https://h/x".to_owned(),
            headers: Vec::new(),
            ..info
        };
        let plain = describe_upload_error("bad", "https://h/x", Some(&same));
        assert!(!plain.contains("Response URL:") && !plain.contains("Headers:"));
    }

    /// Covers: [F-UP-12][F-UP-14]
    #[test]
    fn framework_progress_averages_the_speed_of_the_last_samples_and_always_reports_the_end() {
        // A fake clock: 1000 bytes per 300 ms, then the last bytes
        let mut tracker = UploadProgress::new(4000, 0, 0);
        assert!(!tracker.update(1, 0));
        assert!(tracker.update(999, 300));
        assert_eq!(tracker.info(300).speed.round(), 3333.0);
        tracker.update(1000, 600);
        assert!(tracker.update(2000, 600));
        let info = tracker.info(900);
        assert_eq!((info.position, info.percentage), (4000, 100.0));
        // The clock stops at the end
        assert_eq!(info.elapsed_ms, 600);
    }

    /// Covers: [F-UP-12][F-UP-14]
    #[test]
    fn framework_progress_edge_cases_empty_body_overshoot_and_unknown_speed() {
        // An empty body is complete at once
        let mut empty = UploadProgress::new(0, 0, 0);
        assert!(empty.update(0, 0));
        assert_eq!(empty.info(0).percentage, 100.0);
        // More bytes than the length clamp to the length
        let mut over = UploadProgress::new(10, 0, 0);
        assert!(over.update(50, 1));
        assert_eq!(over.info(1).position, 10);
        // Before a speed sample exists the remaining time is unknown (0)
        let mut slow = UploadProgress::new(100, 0, 0);
        assert!(!slow.update(10, 100));
        assert_eq!(slow.info(100).remaining_ms, 0.0);
        // A start position counts as already sent
        assert_eq!(UploadProgress::new(100, 40, 0).info(0).percentage, 40.0);
        // Only the last ten samples count
        let mut many = UploadProgress::new(1_000_000, 0, 0);
        let mut now = 0;
        // Twelve 300 ms samples of 300 bytes
        for _ in 0..12 {
            now += 300;
            many.update(300, now);
        }
        assert_eq!(many.info(now).speed.round(), 1000.0);
    }

    fn account(protocol: FtpProtocol) -> FtpAccount {
        FtpAccount {
            protocol,
            host: "h".to_owned(),
            port: 21,
            ..FtpAccount::default()
        }
    }

    /// Covers: [F-UP-22]
    #[test]
    fn framework_validation_redirects_are_valid_unimplemented_are_not() {
        let mut registry = Registry::new();
        registry.register(Box::new(Fake { id: "image:Vgyme" })).unwrap();
        let empty = MapConfig::default();
        // FileUploader redirects are always valid; an unregistered or unknown id is not
        assert!(validate_destination(&registry, "image:FileUploader", &empty));
        assert!(!validate_destination(&registry, "image:Imgur", &empty));
        assert!(!validate_destination(&registry, "nope", &empty));
        // An implemented destination answers with its own check
        let blank = MapConfig::from_pairs(&[("vgymeUserKey", "")]);
        let keyed = MapConfig::from_pairs(&[("vgymeUserKey", "k")]);
        assert!(!validate_destination(&registry, "image:Vgyme", &blank));
        assert!(validate_destination(&registry, "image:Vgyme", &keyed));
    }

    /// Covers: [F-UP-22]
    #[test]
    fn framework_validation_remote_storage_accounts() {
        // FTP needs a host and a port
        let ftp = account(FtpProtocol::Ftp);
        assert!(is_valid_remote_storage_account(Some(&ftp)));
        assert!(!is_valid_remote_storage_account(Some(&FtpAccount {
            port: 0,
            ..ftp.clone()
        })));
        assert!(!is_valid_remote_storage_account(Some(&FtpAccount {
            host: " ".to_owned(),
            ..ftp.clone()
        })));
        assert!(!is_valid_remote_storage_account(None));
        // FTPS follows the FTP rule
        assert!(is_valid_remote_storage_account(Some(&account(FtpProtocol::Ftps))));
        // SFTP also needs a user and a password or key file
        let sftp = FtpAccount {
            protocol: FtpProtocol::Sftp,
            username: "u".to_owned(),
            ..ftp
        };
        assert!(!is_valid_remote_storage_account(Some(&sftp)));
        assert!(is_valid_remote_storage_account(Some(&FtpAccount {
            password: "p".to_owned(),
            ..sftp.clone()
        })));
        assert!(is_valid_remote_storage_account(Some(&FtpAccount {
            keypath: "/k".to_owned(),
            ..sftp.clone()
        })));
        // A blank user fails even with a password
        assert!(!is_valid_remote_storage_account(Some(&FtpAccount {
            username: " ".to_owned(),
            password: "p".to_owned(),
            ..sftp
        })));
    }

    /// Covers: [F-UP-03]
    #[test]
    fn framework_file_types_classify_by_extension() {
        // The extension is the text after the last dot, lower case
        assert_eq!(extension_of("a.PNG"), "png");
        assert_eq!(extension_of("noext"), "");
        assert_eq!(extension_of("dir.d/file"), "");
        assert!(is_image_file_name("x.JPG") && !is_image_file_name("x.mp4"));
        assert!(is_video_file_name("x.mkv") && is_text_file_name("x.py"));
        assert!(!is_text_file_name("x.png"));
        // Path.GetFileNameWithoutExtension: a leading dot belongs to the name
        assert_eq!(file_name_without_extension("a/b\\c.tar.gz"), "c.tar");
        assert_eq!(file_name_without_extension(".gitignore"), ".gitignore");
        assert_eq!(file_name_without_extension("plain"), "plain");
    }

    /// Covers: [F-UP-22]
    #[test]
    fn framework_destination_plans_data_and_maps_the_answer() {
        let fake = Fake { id: "image:Vgyme" };
        let config = MapConfig::default();
        // The plan is a request as data, nothing is sent
        let plan = fake
            .plan(
                &UploadInput::File {
                    file_name: "a.png",
                    bytes: &[1, 2],
                },
                &config,
            )
            .unwrap();
        assert!(matches!(plan.first(), Some(Operation::Http(request)) if request.url == "https://h/a.png"));
        // An input the destination cannot take is a plan error
        assert_eq!(
            fake.plan(&UploadInput::Url("u"), &config),
            Err(PlanError::Unsupported("url".to_owned()))
        );
        // The answer is mapped to a result
        let ok = OperationResult::Http(sx_http_codec::HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: b"hi".to_vec(),
        });
        let result = fake.map_results(&[ok]);
        assert_eq!(
            (result.is_success, result.response.as_deref()),
            (true, Some("hi"))
        );
        assert!(!fake.map_results(&[]).is_success);
    }
}
