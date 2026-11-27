//! The OAuth application registrations table (plan P5-04b): shipped ids, and the settings' own values winning over them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_http_codec::registrations::{CLIENT_REGISTRATIONS, ClientRegistration, registration_for};

/// Covers: [F-CU-19]
#[test]
fn every_oauth_account_member_has_a_row_and_this_build_ships_no_keys() {
    // Ported: the `CLIENT_REGISTRATIONS` literal of `features/oauth/registrations.ts` (eleven accounts, all empty)
    assert_eq!(CLIENT_REGISTRATIONS.len(), 11);
    // Each shipped row is empty until the owner records an application registration in ADR 0015
    for (member, row) in CLIENT_REGISTRATIONS {
        assert!(
            row.client_id.is_empty() && row.client_secret.is_empty(),
            "{member}"
        );
    }
    // The members are the config keys of the accounts, without duplicates
    let mut names: Vec<&str> = CLIENT_REGISTRATIONS.iter().map(|(m, _)| *m).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 11);
    assert!(names.contains(&"OneDriveV2OAuth2Info") && names.contains(&"FlickrOAuthInfo"));
}

/// Covers: [F-CU-19]
#[test]
fn the_settings_own_values_win_and_blank_ones_fall_back() {
    // Ported: `registrationFor` precedence (a non-empty settings value beats the shipped one)
    let own = registration_for("BoxOAuth2Info", Some("id"), Some("secret"));
    assert_eq!(
        own,
        ClientRegistration {
            client_id: "id".into(),
            client_secret: "secret".into()
        }
    );
    // A blank or missing value falls back to the shipped row, which is empty here
    assert_eq!(
        registration_for("BoxOAuth2Info", Some(""), None),
        ClientRegistration::default()
    );
    // Each half falls back on its own
    assert_eq!(
        registration_for("BoxOAuth2Info", Some("id"), None).client_secret,
        ""
    );
    // An unknown member has no shipped row
    assert_eq!(
        registration_for("NoSuchOAuth", None, None),
        ClientRegistration::default()
    );
}
