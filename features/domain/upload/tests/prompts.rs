//! Ports of `apps/desktop/test/uploader-prompts.test.ts`: uploader prompts shown as dialogs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Mutex;
use sx_feature_upload::prompts::{DialogHost, DialogSize, UploaderPrompts, parser_select_size};
use sx_sharex_json::{Value, read_json};

/// A dialog host whose answer comes from `reply(kind)`, recording what was asked.
struct Host<F: Fn(&str) -> Option<Value>> {
    reply: F,
    asked: Mutex<Vec<(String, Value)>>,
}

impl<F: Fn(&str) -> Option<Value>> DialogHost for Host<F> {
    fn ask(&self, kind: &str, payload: Value, _size: DialogSize) -> Option<Value> {
        self.asked.lock().unwrap().push((kind.to_owned(), payload));
        (self.reply)(kind)
    }
}

/// A host answering with `reply`.
fn host<F: Fn(&str) -> Option<Value>>(reply: F) -> Host<F> {
    Host {
        reply,
        asked: Mutex::new(vec![]),
    }
}

/// A text answer.
fn s(text: &str) -> Option<Value> {
    Some(Value::String(text.into()))
}

/// Covers: [F-CU-06][S-DEST-06][S-COM-02][S-COM-03]
/// Ported: select opens the S-DEST-06 parser select with the values and returns the chosen value; cancel returns nothing
#[test]
fn select_opens_the_parser_select_with_the_values_and_returns_the_chosen_value_cancel_returns_nothing() {
    // 1. The second button is chosen
    let h = host(|_| s("b"));
    assert_eq!(
        UploaderPrompts::new(&h).select(&["a", "b", "c"]).as_deref(),
        Some("b")
    );
    let asked = h.asked.lock().unwrap();
    assert_eq!(asked[0].0, "parser-select");
    assert_eq!(asked[0].1, read_json(r#"{"options":["a","b","c"]}"#).unwrap());
    // 2. The dialog is dismissed
    assert_eq!(UploaderPrompts::new(&host(|_| None)).select(&["a"]), None);
}

/// Covers: [F-CU-06][S-DEST-06][S-COM-02][S-COM-03]
/// Ported: the parser select window sizes to columns of ten equal-width buttons, never below 300 wide
#[test]
fn the_parser_select_window_sizes_to_columns_of_ten_equal_width_buttons_never_below_300_wide() {
    // 1. One short option keeps the minimum
    let one = parser_select_size(&["a"]);
    assert_eq!((one.width, one.height, one.title), (300, 158, "ShareX - Select"));
    // 2. 25 options make three columns of ten rows; the empty option is not counted
    let names: Vec<String> = (0..25).map(|i| format!("option {i}")).collect();
    let mut options: Vec<&str> = names.iter().map(String::as_str).collect();
    options.push("");
    let many = parser_select_size(&options);
    // Widest text "option 10" = 9 chars → 9 × 8 + 32 = 104 px per button
    assert_eq!(many.width, 3 * 104 + 2 * 6 + 40);
    assert_eq!(many.height, 28 + 68 + 28 + 10 * 34 + 9 * 6);
}

/// Covers: [F-CU-06][S-DEST-06][S-COM-02][S-COM-03][S-NEW-10]
/// Ported: a changed server identity opens the trust prompt; only Trust and continue answers true
#[test]
fn a_changed_server_identity_opens_the_trust_prompt_only_trust_and_continue_answers_true() {
    let request = read_json(
        r#"{"kind":"ssh-host-key","host":"sftp.example.com","port":22,"fingerprint":"SHA256:new","pinned":"SHA256:old"}"#,
    )
    .unwrap();
    // 1. Trusted: the request goes to the dialog as it is
    let yes = host(|_| Some(Value::Bool(true)));
    assert!(UploaderPrompts::new(&yes).trust_server(request.clone()));
    assert_eq!(
        yes.asked.lock().unwrap()[0],
        ("server-trust".to_owned(), request.clone())
    );
    // 2. Cancelled (Cancel upload or the window closed)
    assert!(!UploaderPrompts::new(&host(|_| None)).trust_server(request));
}

/// Covers: [F-CU-06][S-DEST-06][S-COM-02][S-COM-03]
/// Ported: input box, output box and confirm use the common dialogs; confirm is true only for Yes
#[test]
fn input_box_output_box_and_confirm_use_the_common_dialogs_confirm_is_true_only_for_yes() {
    // Typed text for the input box, "Yes" for everything else
    let h = host(|kind| if kind == "input-box" { s("typed") } else { s("Yes") });
    let prompts = UploaderPrompts::new(&h);
    assert_eq!(prompts.input_box("Name", "default").as_deref(), Some("typed"));
    {
        let asked = h.asked.lock().unwrap();
        assert_eq!(asked[0].0, "input-box");
        assert_eq!(
            asked[0].1,
            read_json(r#"{"title":"Name","message":"","initial":"default"}"#).unwrap()
        );
    }
    prompts.output_box("Out", "text");
    assert!(prompts.confirm("Changed", "Trust?"));
    // "No" does not confirm
    assert!(!UploaderPrompts::new(&host(|_| s("No"))).confirm("Changed", "Trust?"));
    let asked = h.asked.lock().unwrap();
    assert_eq!(asked[2].0, "message-box");
    assert_eq!(
        asked[2].1,
        read_json(r#"{"title":"Changed","message":"Trust?","buttons":"YesNo","icon":"question"}"#).unwrap()
    );
}

/// Covers: [F-CU-06][S-DEST-06][S-COM-02][S-COM-03]
/// Ported: the email and YouTube windows get their defaults and return what the user edited
#[test]
fn the_email_and_youtube_windows_get_their_defaults_and_return_what_the_user_edited() {
    let email = read_json(r#"{"to":"x@y.z","subject":"s","body":"b"}"#).unwrap();
    let tube = read_json(r#"{"title":"t","description":"d","visibility":"Private"}"#).unwrap();
    // The answer depends on the window asked
    let (e, t) = (email.clone(), tube.clone());
    let h = host(move |kind| {
        // Only this case takes the branch
        Some(if kind == "email-upload" {
            e.clone()
        } else {
            t.clone()
        })
    });
    let prompts = UploaderPrompts::new(&h);
    let defaults = read_json(r#"{"to":"","subject":"Subject","body":"Body"}"#).unwrap();
    assert_eq!(prompts.email_window(defaults), Some(email));
    assert_eq!(
        prompts.youtube_options(read_json(r#"{"title":"t0"}"#).unwrap()),
        Some(tube)
    );
    // Both windows were asked in order
    let kinds: Vec<String> = h.asked.lock().unwrap().iter().map(|a| a.0.clone()).collect();
    assert_eq!(kinds, ["email-upload", "youtube-options"]);
    // A dismissed email window returns nothing
    assert_eq!(
        UploaderPrompts::new(&host(|_| None)).email_window(read_json("{}").unwrap()),
        None
    );
}
