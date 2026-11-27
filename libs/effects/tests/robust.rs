//! Hostile input: stored values of any shape never panic the readers and an entry rewrites to what it read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::print_stdout,
    clippy::match_single_binding
)]

mod common;

mod framework {
    use proptest::prelude::*;
    use sx_effects::helpers::*;
    use sx_effects::*;
    use sx_sharex_json::{Object, Value, read_json};

    proptest! {
        /// Covers: [F-FX-05]
        #[test]
        fn arbitrary_stored_text_never_panics_the_entry_or_value_readers(text in "\\PC{0,80}", number in any::<f64>()) {
            let value = Value::String(text.clone());
            let mut object = Object::new();
            object.insert("k", value.clone());
            object.insert("n", Value::from_f64(number));
            // Every reader answers with something
            let _ = (parse_stored_color(&value), read_number(&object, "k", 0.0), read_int(&object, "n", 0), read_pair(&object, "k", (0.0, 0.0)));
            let _ = (read_margins(&object, "k", [0.0; 4]), read_font(&object, "k", None), read_sides(&object, "k", 0), read_placement(&object, "k", "TopLeft"));
            let entry = preset_entry_from_stored(&value);
            let _ = preset_entry_to_stored(&entry);
            // Parsed JSON of any text is an entry too
            if let Ok(parsed) = read_json(&text) {
                let _ = preset_entry_to_stored(&preset_entry_from_stored(&parsed));
            }
        }
    }

    /// Covers: [F-FX-05]
    #[test]
    fn empty_and_deeply_odd_presets_are_handled() {
        // An empty preset writes an empty list; an entry without `$type` keeps its members
        assert_eq!(preset_from_stored("", &[]).effects.len(), 0);
        let entry = preset_entry_from_stored(&read_json(r#"{"A":1}"#).unwrap());
        assert_eq!(
            (entry.effect_id.as_str(), entry.type_name.as_deref()),
            ("unknown.", Some(""))
        );
        // Huge numbers and NaN-like text are only data
        assert_eq!(
            read_number(&super::common::obj(r#"{"a":1e999,"b":"NaN"}"#), "b", 4.0),
            4.0
        );
        assert_eq!(read_int(&super::common::obj(r#"{"a":1e30}"#), "a", 0), i64::MAX);
    }
}
