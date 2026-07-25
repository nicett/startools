#[path = "../build_support/github_oauth_env.rs"]
mod github_oauth_env;

use github_oauth_env::{render_generated_module, resolve_credentials, OAuthBuildCredentials};

#[test]
fn process_environment_takes_precedence_over_dotenv() {
    let credentials = resolve_credentials(
        Some(" env-client-id "),
        Some("env-client-secret"),
        Some("dotenv-client-id"),
        Some("dotenv-client-secret"),
        "release",
    )
    .expect("complete credentials should resolve")
    .expect("credentials should be present");

    assert_eq!(credentials.client_id(), "env-client-id");
    assert_eq!(credentials.client_secret(), "env-client-secret");
}

#[test]
fn dotenv_fills_missing_environment_values() {
    let credentials = resolve_credentials(
        Some("env-client-id"),
        Some("   "),
        Some("dotenv-client-id"),
        Some(" dotenv-client-secret "),
        "release",
    )
    .expect("dotenv should fill the missing value")
    .expect("credentials should be present");

    assert_eq!(credentials.client_id(), "env-client-id");
    assert_eq!(credentials.client_secret(), "dotenv-client-secret");
}

#[test]
fn debug_allows_a_fully_missing_pair() {
    assert_eq!(
        resolve_credentials(None, None, None, None, "debug"),
        Ok(None)
    );
}

#[test]
fn partial_pairs_are_always_rejected() {
    let expected = Err("GitHub OAuth Client ID and Client Secret must be configured together");

    assert_eq!(
        resolve_credentials(Some("client-id"), None, None, None, "debug"),
        expected
    );
    assert_eq!(
        resolve_credentials(None, Some("client-secret"), None, None, "release"),
        expected
    );
    assert_eq!(
        resolve_credentials(None, None, Some("dotenv-client-id"), None, "debug"),
        expected
    );
    assert_eq!(
        resolve_credentials(None, None, None, Some("dotenv-client-secret"), "release"),
        expected
    );
}

#[test]
fn release_rejects_a_missing_pair_without_exposing_values() {
    let error = resolve_credentials(None, None, None, None, "release").unwrap_err();

    assert_eq!(
        error,
        "release builds require GitHub OAuth build credentials"
    );
    assert!(!error.contains("client"));
}

#[test]
fn credential_debug_output_is_redacted() {
    let credentials = OAuthBuildCredentials::new("fixture-client-id", "fixture-client-secret");
    let debug = format!("{credentials:?}");
    let generated = render_generated_module(Some(&credentials));

    assert!(!debug.contains("fixture-client-secret"));
    assert!(debug.contains("<redacted>"));
    assert!(generated.contains("fixture-client-id"));
    assert!(generated.contains("fixture-client-secret"));
}

#[test]
fn generated_module_contains_both_constants_for_some_credentials() {
    let credentials = OAuthBuildCredentials::new("fixture-client-id", "fixture-client-secret");
    let generated = render_generated_module(Some(&credentials));

    assert!(generated.contains("pub const GITHUB_CLIENT_ID: Option<&str> = Some("));
    assert!(generated.contains("pub const GITHUB_CLIENT_SECRET: Option<&str> = Some("));
}

#[test]
fn generated_module_contains_none_constants_without_credentials() {
    let generated = render_generated_module(None);

    assert!(generated.contains("pub const GITHUB_CLIENT_ID: Option<&str> = None;"));
    assert!(generated.contains("pub const GITHUB_CLIENT_SECRET: Option<&str> = None;"));
}

#[test]
fn generated_module_escapes_rust_string_special_characters() {
    let credentials =
        OAuthBuildCredentials::new("fixture\"client\\id\nline", "fixture\"secret\\value\nline");
    let generated = render_generated_module(Some(&credentials));
    let expected_client_id = format!("Some({:?})", credentials.client_id());
    let expected_client_secret = format!("Some({:?})", credentials.client_secret());

    assert!(generated.contains(&expected_client_id));
    assert!(generated.contains(&expected_client_secret));
}
