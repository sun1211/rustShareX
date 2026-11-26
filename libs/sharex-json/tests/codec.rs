//! Ported from `$TS packages/core/test/sharex-json/codec.test.ts` (same behaviours, same tags) plus the Rust-only
//! limit, malformed-input and property tests.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use sx_sharex_json::{
    DPAPI_TAG, Eol, JsonError, KnownOrRaw, MAX_DEPTH, MAX_FILE_BYTES, MAX_STRING_BYTES, NamedEnum, Number,
    Object, StoredSecret, Syntax, TypeNameRegistry, Value, WriteOptions, bare_type_name, classify_secret,
    from_value, read_enum, read_json, set_enum, to_value, write_enum, write_json, write_secret,
};

/// Writes with the default options (LF).
fn write(value: &Value) -> String {
    write_json(value, WriteOptions::default()).unwrap()
}

/// The names of the TS lenient-enum test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Ask,
    Overwrite,
    UniqueName,
    Cancel,
}

impl NamedEnum for Action {
    const MEMBERS: &'static [(&'static str, i64, Self)] = &[
        ("Ask", 0, Self::Ask),
        ("Overwrite", 1, Self::Overwrite),
        ("UniqueName", 2, Self::UniqueName),
        ("Cancel", 3, Self::Cancel),
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Ask => "Ask",
            Self::Overwrite => "Overwrite",
            Self::UniqueName => "UniqueName",
            Self::Cancel => "Cancel",
        }
    }
}

mod reader {
    use super::*;

    #[test]
    fn parses_standard_json_and_keeps_key_order() {
        let v = read_json(r#"{"b":1,"a":[true,false,null],"c":{"x":"y"}}"#).unwrap();
        let object = v.as_object().unwrap();
        assert_eq!(object.keys().collect::<Vec<_>>(), ["b", "a", "c"]);
        // The explicit null stays an explicit null
        assert_eq!(
            object.get("a").unwrap().as_array().unwrap().get(2),
            Some(&Value::Null)
        );
    }

    /// Covers: [F-SET-07]
    #[test]
    fn tolerates_comments_trailing_commas_single_quotes_unquoted_names_and_a_bom() {
        let v = read_json("\u{feff}// c\n{ /* x */ a: 'it\\'s', b: [1,2,], }").unwrap();
        let object = v.as_object().unwrap();
        assert_eq!(object.get("a"), Some(&Value::from("it's")));
        assert_eq!(
            object.get("b"),
            Some(&Value::Array(vec![Value::from(1), Value::from(2)]))
        );
    }

    /// Covers: [F-SET-07]
    #[test]
    fn keeps_float_literals_that_js_would_reformat() {
        let v = read_json(r#"{"a":1.0,"b":0.10,"c":1e5,"d":1.5,"e":12345678901234567890,"f":-3}"#).unwrap();
        let o = v.as_object().unwrap();
        // Literal text survives verbatim for the forms a plain double would reformat
        let text = |key: &str| match o.get(key) {
            Some(Value::Number(n)) => n.text().to_owned(),
            other => panic!("{key}: {other:?}"),
        };
        assert_eq!(text("a"), "1.0");
        assert_eq!(text("b"), "0.10");
        assert_eq!(text("c"), "1e5");
        assert_eq!(text("d"), "1.5");
        assert_eq!(o.get("e").unwrap().as_f64(), Some(1.234_567_890_123_456_8e19));
        assert_eq!(o.get("f").unwrap().as_f64(), Some(-3.0));
    }

    #[test]
    fn decodes_escapes() {
        assert_eq!(
            read_json(r#""a\n\u00e9\"\\\/""#).unwrap(),
            Value::from("a\né\"\\/")
        );
    }

    #[test]
    fn rejects_malformed_input_with_a_typed_error() {
        // Each malformed text must fail with the message the TS reader used
        let message = |text: &str| read_json(text).unwrap_err().to_string();
        assert!(message("{").contains("Invalid JSON"));
        assert!(message(r#"{"a" 1}"#).contains("expected ':'"));
        assert!(message("1 2").contains("trailing"));
        assert!(message(r#""abc"#).contains("unterminated"));
        assert!(message("").contains("end of input"));
    }

    #[test]
    fn reports_the_byte_offset_of_the_problem() {
        assert_eq!(
            read_json(r#"{"a" 1}"#).unwrap_err(),
            JsonError::Invalid {
                offset: 5,
                syntax: Syntax::ExpectedColon
            }
        );
    }

    // Rust-only edge cases of the reader (convention §17.2: invalid / boundary / failure path)
    #[test]
    fn rejects_a_missing_comma_between_members_like_newtonsoft() {
        // Original: Newtonsoft throws on `{"a":1 "b":2}`; the TS reader accepted it
        assert!(matches!(
            read_json(r#"{"a":1 "b":2}"#),
            Err(JsonError::Invalid {
                syntax: Syntax::ExpectedCommaOrClose,
                ..
            })
        ));
        assert!(read_json("[1 2]").is_err());
    }

    #[test]
    fn rejects_a_leading_comma_and_unterminated_comment_and_bad_unicode_escape() {
        // A comma may trail but never lead
        assert!(read_json("[,1]").is_err());
        assert!(read_json("{,}").is_err());
        assert!(matches!(
            read_json("/* open"),
            Err(JsonError::Invalid {
                syntax: Syntax::UnterminatedComment,
                ..
            })
        ));
        assert!(matches!(
            read_json(r#""\u12G4""#),
            Err(JsonError::Invalid {
                syntax: Syntax::BadUnicodeEscape,
                ..
            })
        ));
        assert!(matches!(
            read_json("\"abc\\"),
            Err(JsonError::Invalid {
                syntax: Syntax::UnterminatedEscape,
                ..
            })
        ));
    }

    #[test]
    fn rejects_garbage_literals_and_dangling_signs() {
        for text in ["-", "tru", "nul", "@", "{a}", "{\"a\":}", "1.", "1e"] {
            assert!(read_json(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn joins_surrogate_pairs_and_replaces_lone_surrogates() {
        assert_eq!(read_json(r#""\ud83d\ude00""#).unwrap(), Value::from("😀"));
        assert_eq!(read_json(r#""\ud83dx""#).unwrap(), Value::from("\u{fffd}x"));
        // A high surrogate followed by a non-surrogate escape keeps the second escape
        assert_eq!(read_json(r#""\ud83d\u0041""#).unwrap(), Value::from("\u{fffd}A"));
    }

    #[test]
    fn later_duplicate_keys_win_and_keep_the_first_position() {
        let v = read_json(r#"{"a":1,"b":2,"a":3}"#).unwrap();
        assert_eq!(write(&v), "{\n  \"a\": 3,\n  \"b\": 2\n}");
    }

    #[test]
    fn handles_multibyte_text_in_names_values_and_comments() {
        let v = read_json("{\"ключ\": \"値😀\" // ✓\n}").unwrap();
        assert_eq!(v.as_object().unwrap().get("ключ"), Some(&Value::from("値😀")));
    }
}

mod limits {
    use super::*;

    #[test]
    fn accepts_nesting_at_the_depth_limit_and_rejects_one_more() {
        let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(read_json(&nested(MAX_DEPTH)).is_ok());
        assert_eq!(
            read_json(&nested(MAX_DEPTH + 1)).unwrap_err(),
            JsonError::TooDeep { max: MAX_DEPTH }
        );
        // A hostile megabyte of brackets is refused without overflowing the stack
        assert!(read_json(&"[".repeat(1_000_000)).is_err());
    }

    #[test]
    fn refuses_a_file_over_the_size_limit_before_parsing() {
        let big = " ".repeat(MAX_FILE_BYTES + 1);
        assert_eq!(
            read_json(&big).unwrap_err(),
            JsonError::TooLarge {
                len: MAX_FILE_BYTES + 1,
                max: MAX_FILE_BYTES
            }
        );
    }

    #[test]
    fn refuses_a_string_over_the_string_limit() {
        let text = format!("\"{}\"", "a".repeat(MAX_STRING_BYTES + 1));
        assert!(matches!(read_json(&text), Err(JsonError::StringTooLong { .. })));
        // Exactly at the limit is fine
        let ok = format!("\"{}\"", "a".repeat(MAX_STRING_BYTES));
        assert!(read_json(&ok).is_ok());
    }

    #[test]
    fn the_writer_refuses_values_deeper_than_the_limit() {
        let mut value = Value::Array(vec![]);
        // One level more than the reader accepts
        for _ in 0..=MAX_DEPTH + 1 {
            value = Value::Array(vec![value]);
        }
        assert_eq!(
            write_json(&value, WriteOptions::default()).unwrap_err(),
            JsonError::TooDeep { max: MAX_DEPTH }
        );
    }
}

mod writer {
    use super::*;

    #[test]
    fn writes_newtonsoft_indented_format() {
        // Nested object D holds an array; empty containers B and C stay on one line
        let mut d = Object::new();
        d.insert("E", Value::Array(vec![Value::from(1), Value::from("x")]));
        let mut o = Object::new();
        o.insert("A", Value::from(1));
        o.insert("B", Value::Array(vec![]));
        o.insert("C", Value::Object(Object::new()));
        o.insert("D", Value::Object(d));
        o.insert("F", Value::Null);
        o.insert("G", Value::from(true));
        assert_eq!(
            write(&Value::Object(o)),
            "{\n  \"A\": 1,\n  \"B\": [],\n  \"C\": {},\n  \"D\": {\n    \"E\": [\n      1,\n      \"x\"\n    ]\n  },\n  \"F\": null,\n  \"G\": true\n}"
        );
    }

    #[test]
    fn supports_crlf() {
        let mut o = Object::new();
        o.insert("A", Value::from(1));
        assert_eq!(
            write_json(&Value::Object(o), WriteOptions { eol: Eol::CrLf }).unwrap(),
            "{\r\n  \"A\": 1\r\n}"
        );
    }

    #[test]
    fn escapes_like_newtonsoft_and_leaves_markup_and_unicode_alone() {
        assert_eq!(
            write(&Value::from("a\"\\\n\t\u{1}<>&'é😀")),
            "\"a\\\"\\\\\\n\\t\\u0001<>&'é😀\""
        );
        // Boundary: U+001F is escaped, U+0020 and U+007F are not
        assert_eq!(write(&Value::from("\u{1f} \u{7f}")), "\"\\u001f \u{7f}\"");
    }

    /// Covers: [F-SET-07]
    #[test]
    fn round_trips_raw_numbers_and_explicit_nulls_byte_for_byte() {
        let source = "{\n  \"Scale\": 1.0,\n  \"Opacity\": 0.10,\n  \"Name\": null,\n  \"Unknown\": {\n    \"Keep\": [\n      1,\n      2\n    ]\n  }\n}";
        assert_eq!(write(&read_json(source).unwrap()), source);
    }

    #[test]
    fn writes_non_finite_numbers_as_null() {
        // The TS writer printed `null` for NaN; undefined members do not exist in a Rust tree
        let mut o = Object::new();
        o.insert("b", Value::from_f64(f64::NAN));
        o.insert("c", Value::from_f64(f64::INFINITY));
        assert_eq!(write(&Value::Object(o)), "{\n  \"b\": null,\n  \"c\": null\n}");
    }

    #[test]
    fn reformats_whitespace_different_input_to_the_canonical_form() {
        assert_eq!(
            write(&read_json(r#"{"a":  [ 1 , 2 ]}"#).unwrap()),
            "{\n  \"a\": [\n    1,\n    2\n  ]\n}"
        );
    }

    #[test]
    fn writes_doubles_like_newtonsoft() {
        // Original: double.ToString("R") — whole doubles keep a ".0" in JSON, exponents are E+nn / E-nn
        assert_eq!(Number::from_f64(3.0).unwrap().text(), "3.0");
        assert_eq!(Number::from_f64(0.1).unwrap().text(), "0.1");
        assert_eq!(Number::from_f64(-2.5).unwrap().text(), "-2.5");
        assert_eq!(Number::from_f64(1e16).unwrap().text(), "1E+16");
        assert_eq!(Number::from_f64(1e-7).unwrap().text(), "1E-07");
        assert!(Number::from_f64(f64::NAN).is_none());
    }
}

mod plain_conversion {
    use super::*;

    #[test]
    fn maps_null_members_to_absent_and_keeps_array_nulls() {
        let plain = read_json(r#"{"a":null,"b":1.0,"c":[null,2],"d":{"e":null}}"#)
            .unwrap()
            .to_plain();
        assert_eq!(
            write(&plain),
            "{\n  \"b\": 1.0,\n  \"c\": [\n    null,\n    2\n  ],\n  \"d\": {}\n}"
        );
        assert!(read_json("{}").unwrap().as_object().is_some());
    }
}

mod lenient_enums {
    use super::*;

    #[test]
    fn reads_known_names_case_insensitively_and_numeric_values() {
        let r = read_enum(Some(&Value::from("overwrite")), Action::Ask);
        assert_eq!(
            (r.field.value, r.field.raw, r.unknown),
            (Action::Overwrite, None, false)
        );
        assert_eq!(
            read_enum(Some(&Value::from(2)), Action::Ask).field.value,
            Action::UniqueName
        );
    }

    /// Covers: [F-SET-07][FS-02-14]
    #[test]
    fn keeps_an_unknown_name_and_writes_it_back_until_the_user_changes_it() {
        // An unknown name reads as the fallback but keeps the raw string
        let r = read_enum(Some(&Value::from("FutureAction")), Action::Ask);
        assert!(r.unknown);
        assert_eq!(r.field.value, Action::Ask);
        assert_eq!(write_enum(&r.field), "FutureAction");
        assert_eq!(write_enum(&set_enum(Action::Cancel)), "Cancel");
    }

    #[test]
    fn falls_back_for_missing_values_without_flagging_them() {
        let r = read_enum(None, Action::Ask);
        assert_eq!(
            (r.field.value, r.field.raw, r.unknown),
            (Action::Ask, None, false)
        );
    }

    #[test]
    fn flags_unusable_shapes_and_out_of_range_numbers() {
        assert!(read_enum(Some(&Value::from(99)), Action::Ask).unknown);
        assert!(read_enum(Some(&Value::from(true)), Action::Ask).unknown);
        assert!(read_enum(Some(&Value::Null), Action::Ask).unknown);
    }

    #[test]
    fn known_or_raw_survives_a_serde_round_trip() {
        let list: Vec<KnownOrRaw<Action>> =
            from_value(&read_json(r#"["cancel", "Future", 1, 77]"#).unwrap()).unwrap();
        assert_eq!(list[0], KnownOrRaw::Known(Action::Cancel));
        assert_eq!(list[1], KnownOrRaw::Raw("Future".to_owned()));
        assert_eq!(list[2], KnownOrRaw::Known(Action::Overwrite));
        assert_eq!(list[3], KnownOrRaw::Raw("77".to_owned()));
        assert_eq!(list[1].resolve(Action::Ask), Action::Ask);
        // Known names are written in their canonical case, raw ones unchanged
        assert_eq!(
            write(&to_value(&list).unwrap()),
            "[\n  \"Cancel\",\n  \"Future\",\n  \"Overwrite\",\n  \"77\"\n]"
        );
    }
}

mod type_names_and_secrets {
    use super::*;

    #[test]
    fn maps_dotnet_type_names_both_ways_and_strips_assemblies() {
        let registry = TypeNameRegistry::new([("BrightnessImageEffect", "legacy.Brightness")]);
        assert_eq!(
            registry.to_core_id("BrightnessImageEffect"),
            Some("legacy.Brightness")
        );
        assert_eq!(
            registry.to_dotnet_name("legacy.Brightness"),
            Some("BrightnessImageEffect")
        );
        assert_eq!(registry.to_core_id("Nope"), None);
        assert_eq!(
            bare_type_name("ShareX.ImageEffectsLib.BrightnessImageEffect, ShareX.ImageEffectsLib"),
            "BrightnessImageEffect"
        );
        // Boundary: no namespace, no assembly, padded
        assert_eq!(bare_type_name("Blur"), "Blur");
        assert_eq!(bare_type_name(" Ns.Blur "), "Blur");
    }

    /// Covers: [F-SET-19]
    #[test]
    fn classifies_dpapi_values_without_decoding_them() {
        let s = classify_secret(&format!("{DPAPI_TAG}AQAAANCMnd8B"));
        assert_eq!(s, StoredSecret::Dpapi("AQAAANCMnd8B".to_owned()));
        assert_eq!(write_secret(&s), format!("{DPAPI_TAG}AQAAANCMnd8B"));
        assert_eq!(classify_secret("plain"), StoredSecret::Plain("plain".to_owned()));
        // Boundary: the marker alone is an empty blob
        assert_eq!(classify_secret(DPAPI_TAG), StoredSecret::Dpapi(String::new()));
    }
}

mod serde_bridge {
    use super::*;

    #[test]
    fn typed_values_keep_field_order_and_floats_keep_a_decimal_point() {
        // Field order Z, A (not alphabetical) must be the key order on the wire
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct Sample {
            #[serde(rename = "Z")]
            z: f64,
            #[serde(rename = "A")]
            a: i64,
            #[serde(rename = "Opaque")]
            opaque: Value,
        }
        let sample = Sample {
            z: 3.0,
            a: 7,
            opaque: read_json(r#"{"R":1,"G":2}"#).unwrap(),
        };
        let text = write(&to_value(&sample).unwrap());
        assert_eq!(
            text,
            "{\n  \"Z\": 3.0,\n  \"A\": 7,\n  \"Opaque\": {\n    \"R\": 1,\n    \"G\": 2\n  }\n}"
        );
        let back: Sample = from_value(&read_json(&text).unwrap()).unwrap();
        assert_eq!(back, sample);
    }

    #[test]
    fn a_value_of_the_wrong_shape_is_an_error_not_a_panic() {
        let result: Result<Vec<i64>, JsonError> = from_value(&Value::from("x"));
        assert!(matches!(result, Err(JsonError::Serde(_))));
    }
}

/// Strategy for arbitrary JSON values (bounded depth and size) as text, including unknown keys.
fn arbitrary_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::from),
        (-1.0e9f64..1.0e9f64).prop_map(Value::from_f64),
        "\\PC{0,12}".prop_map(Value::String),
    ];
    leaf.prop_recursive(4, 48, 6, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..5).prop_map(Value::Array),
            prop::collection::vec(("[A-Za-z$_][A-Za-z0-9_]{0,8}", inner), 0..5)
                .prop_map(|members| Value::Object(members.into_iter().collect())),
        ]
    })
}

proptest! {
    /// Covers: [F-SET-07]
    #[test]
    fn random_json_with_unknown_keys_survives_read_then_write(value in arbitrary_value()) {
        let text = write(&value);
        let again = read_json(&text).unwrap();
        // read → write → read is equal, and the text is a fixed point of the writer
        prop_assert_eq!(&again, &value);
        prop_assert_eq!(write(&again), text);
    }

    #[test]
    fn arbitrary_text_never_panics_the_reader(text in "\\PC{0,200}") {
        // Malformed inputs return errors; valid ones round-trip
        if let Ok(value) = read_json(&text) {
            prop_assert!(read_json(&write(&value)).is_ok());
        }
    }

    #[test]
    fn json_syntax_soup_never_panics_the_reader(text in "[\\[\\]{}:,\"'/*\\\\ \\n0-9a-eE.+utrfnl-]{0,120}") {
        let _ = read_json(&text);
    }
}
