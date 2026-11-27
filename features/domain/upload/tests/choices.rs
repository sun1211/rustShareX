//! Ports of the destination-choice case of `$TS upload-service.test.ts` (FS-10-05) and the FTP/custom override pick (FS-10-04).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_upload::choices::{
    CustomUploaders, DataKind, DestinationChoice, Overrides, between_or_default, list_destination_choices,
    pick,
};
use sx_sharex_json::read_json;
use sx_uploaders::registry::Registry;
use sx_uploaders::types::{
    ConfigSource, Destination, MapConfig, Operation, OperationResult, PlanError, UploadInput, UploadResult,
};

/// A destination whose settings check answers a fixed value; planning is not part of what the choices read.
struct Fixed(&'static str, bool);

impl Destination for Fixed {
    fn id(&self) -> &str {
        self.0
    }
    fn check_config(&self, _config: &dyn ConfigSource) -> bool {
        self.1
    }
    fn plan(
        &self,
        _input: &UploadInput<'_>,
        _config: &dyn ConfigSource,
    ) -> Result<Vec<Operation>, PlanError> {
        Err(PlanError::Unsupported("not planned in this test".into()))
    }
    fn map_results(&self, _results: &[OperationResult]) -> UploadResult {
        UploadResult::default()
    }
}

/// The two custom uploaders of the `$TS` case, selected index 0.
fn customs() -> CustomUploaders {
    let doc = read_json(
        r#"{"CustomUploadersList":[{"Name":"Mock host","RequestURL":"http://a.example/up"},{"Name":"","RequestURL":"https://b.example:8080/x"}],"CustomImageUploaderSelected":0}"#,
    )
    .unwrap();
    CustomUploaders::from_doc(&doc)
}

/// A registry with a valid custom image uploader and an invalid file host.
fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(Box::new(Fixed("image:CustomImageUploader", true)))
        .unwrap();
    r.register(Box::new(Fixed("file:Box", false))).unwrap();
    r
}

/// The custom name of the first choice for image data under `over`.
fn first_name(over: &Overrides) -> Option<String> {
    list_destination_choices(
        &registry(),
        &MapConfig::default(),
        &customs(),
        DataKind::Image,
        Some(over),
    )
    .remove(0)
    .custom_name
}

/// Covers: [F-PIPE-02][FS-08-05][FS-10-05]
/// Ported: custom uploaders are offered as "Custom [name]": the selected one, or the task's override
#[test]
fn custom_uploaders_are_offered_as_custom_name_the_selected_one_or_the_tasks_override() {
    // 1. Only valid destinations of the image kinds; the custom one carries the selected uploader's name
    let choices = list_destination_choices(
        &registry(),
        &MapConfig::default(),
        &customs(),
        DataKind::Image,
        None,
    );
    assert_eq!(
        choices,
        vec![DestinationChoice {
            id: "image:CustomImageUploader".into(),
            label: "CustomImageUploader".into(),
            custom_name: Some("Mock host".into())
        }]
    );
    // 2. A task that overrides the custom uploader uses its index; a nameless uploader shows the host of its URL
    let over = |i| Overrides {
        custom: true,
        custom_index: i,
        ..Overrides::default()
    };
    assert_eq!(first_name(&over(1)).as_deref(), Some("b.example"));
    // 3. An out-of-range override falls back to the first uploader (BetweenOrDefault)
    assert_eq!(first_name(&over(9)).as_deref(), Some("Mock host"));
    // 4. Text data offers no image hosts
    let text = list_destination_choices(
        &registry(),
        &MapConfig::default(),
        &customs(),
        DataKind::Text,
        None,
    );
    assert!(text.is_empty());
}

/// Covers: [FS-10-04]
/// A task that overrides the FTP account picks it by index, clamped to the list like BetweenOrDefault; without the override the
/// stored selection counts.
#[test]
fn the_ftp_override_picks_an_account_by_index_and_clamps_it() {
    let accounts = ["one", "two", "three"];
    // 1. In range picks that account
    assert_eq!(pick(&accounts, Some(2), 0), Some(&"three"));
    // 2. Negative and too large fall back to the first
    assert_eq!(between_or_default(-1, 3), 0);
    assert_eq!(between_or_default(3, 3), 0);
    assert_eq!(pick(&accounts, Some(7), 1), Some(&"one"));
    // 3. Without the override the stored selection counts
    assert_eq!(pick(&accounts, None, 1), Some(&"two"));
    // 4. An empty list has nothing to pick
    assert_eq!(pick::<&str>(&[], Some(0), 0), None);
}
