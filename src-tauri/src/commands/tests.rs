use super::external_url::validate_external_url;
use super::oauth_config::{embedded_github_oauth_config_from_pair, EmbeddedGitHubOAuthConfig};
use super::settings_commands::load_settings_payload_for_state;
use super::settings_merge::{merge_settings, merge_settings_patch, non_empty};
use super::settings_payload::load_settings_payload;
use super::sync_payload::request_sync_payload;
use super::{
    account_session::mount_active_account_into_state, sanitize_command_error,
    sanitize_purge_command_error, SettingsPatchInput,
};
use crate::{
    app_state::{AppState, MountedAccountState},
    error::AppError,
    github::SyncSupervisor,
    storage::{AppSettings, Db, SettingsInput, SyncTriggerSource},
};
use std::{fs, path::PathBuf};
use uuid::Uuid;

fn unique_temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("startools-commands-{label}-{}", Uuid::new_v4()))
}

#[test]
fn sanitize_command_error_preserves_kind_and_replaces_storage_details() {
    let error = sanitize_command_error(
        AppError::Storage("sqlite open failed at C:\\secret\\app.sqlite".to_string()),
        "Failed to load dashboard data",
    );

    assert_eq!(error.kind, "storage");
    assert_eq!(error.message, "Failed to load dashboard data");
    assert!(!error.message.contains("C:\\secret\\app.sqlite"));
    assert!(!error.message.contains("sqlite open failed"));
}

#[test]
fn sanitize_command_error_preserves_kind_and_replaces_config_details() {
    let error = sanitize_command_error(
        AppError::Config("invalid base dir /private/backend/path".to_string()),
        "Failed to load settings",
    );

    assert_eq!(error.kind, "config");
    assert_eq!(error.message, "Failed to load settings");
    assert!(!error.message.contains("/private/backend/path"));
    assert!(!error.message.contains("invalid base dir"));
}

#[test]
fn sanitize_purge_command_error_preserves_running_sync_message() {
    let error = sanitize_purge_command_error(AppError::Config(
        "Cannot purge account while sync is still running".to_string(),
    ));

    assert_eq!(error.kind, "config");
    assert_eq!(
        error.message,
        "Cannot purge account while sync is still running"
    );
}

#[test]
fn sanitize_purge_command_error_preserves_running_repository_jobs_message() {
    let error = sanitize_purge_command_error(AppError::Config(
        "Cannot purge account while repository jobs are still running".to_string(),
    ));

    assert_eq!(error.kind, "config");
    assert_eq!(
        error.message,
        "Cannot purge account while repository jobs are still running"
    );
}

#[test]
fn sanitize_purge_command_error_replaces_other_details() {
    let error = sanitize_purge_command_error(AppError::Storage(
        "delete account storage: C:\\secret\\account".to_string(),
    ));

    assert_eq!(error.kind, "storage");
    assert_eq!(error.message, "Failed to purge account and sign out");
    assert!(!error.message.contains("C:\\secret\\account"));
}

#[test]
fn merge_settings_preserves_existing_values_when_patch_field_is_none() {
    let merged = merge_settings(
        Some(AppSettings {
            github_client_id: Some("Iv1.local".to_string()),
            github_client_secret: Some("ghs_local".to_string()),
            github_token: Some("gho_local".to_string()),
            active_account_id: Some(7),
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: None,
            chat_api_key: None,
            chat_model: Some("gpt-test".to_string()),
            embedding_provider: None,
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: None,
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        }),
        SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("gho_new".to_string()),
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: None,
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: None,
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("BAAI/bge-m3".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        },
    );

    assert_eq!(merged.github_client_id.as_deref(), Some("Iv1.local"));
    assert_eq!(merged.github_client_secret.as_deref(), Some("ghs_local"));
    assert_eq!(merged.github_token.as_deref(), Some("gho_new"));
    assert_eq!(merged.active_account_id, Some(7));
    assert_eq!(merged.chat_model.as_deref(), Some("gpt-test"));
    assert_eq!(
        merged.active_embedding_provider.as_deref(),
        Some("local-fastembed")
    );
    assert_eq!(
        merged.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
}

#[test]
fn merge_settings_can_clear_optional_secret_fields() {
    let merged = merge_settings_patch(
        Some(AppSettings {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: Some("https://chat.example.test/v1".to_string()),
            chat_api_key: Some("sk-chat".to_string()),
            chat_model: Some("gpt-test".to_string()),
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_base_url: Some("https://embedding.example.test/v1".to_string()),
            embedding_api_key: Some("sk-embedding".to_string()),
            embedding_model: Some("text-embedding-test".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: Some(0.15),
            output_price_per_million: Some(0.6),
        }),
        SettingsPatchInput {
            chat_api_key: Some(None),
            embedding_api_key: Some(None),
            ..SettingsPatchInput::default()
        },
    );

    assert_eq!(merged.chat_api_key, None);
    assert_eq!(merged.embedding_api_key, None);
}

#[test]
fn merge_settings_patch_preserves_existing_values_when_fields_are_omitted() {
    let merged = merge_settings_patch(
        Some(AppSettings {
            github_client_id: Some("Iv1.local".to_string()),
            github_client_secret: Some("ghs_local".to_string()),
            github_token: Some("gho_local".to_string()),
            active_account_id: Some(7),
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: Some("https://chat.example.test/v1".to_string()),
            chat_api_key: Some("sk-chat".to_string()),
            chat_model: Some("gpt-test".to_string()),
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_base_url: Some("https://embedding.example.test/v1".to_string()),
            embedding_api_key: Some("sk-embedding".to_string()),
            embedding_model: Some("text-embedding-test".to_string()),
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            input_price_per_million: Some(0.15),
            output_price_per_million: Some(0.6),
        }),
        SettingsPatchInput::default(),
    );

    assert_eq!(merged.chat_api_key.as_deref(), Some("sk-chat"));
    assert_eq!(
        merged.chat_base_url.as_deref(),
        Some("https://chat.example.test/v1")
    );
    assert_eq!(merged.embedding_api_key.as_deref(), Some("sk-embedding"));
    assert_eq!(
        merged.embedding_base_url.as_deref(),
        Some("https://embedding.example.test/v1")
    );
    assert_eq!(merged.input_price_per_million, Some(0.15));
    assert_eq!(merged.output_price_per_million, Some(0.6));
}

#[test]
fn settings_patch_command_input_deserializes_omitted_null_and_value_distinctly() {
    let omitted: SettingsPatchInput = serde_json::from_str("{}").unwrap();
    assert_eq!(omitted.chat_api_key, None);
    assert_eq!(omitted.chat_base_url, None);
    assert_eq!(omitted.input_price_per_million, None);

    let cleared: SettingsPatchInput = serde_json::from_str(
        r#"{"chat_api_key":null,"chat_base_url":null,"input_price_per_million":null}"#,
    )
    .unwrap();
    assert_eq!(cleared.chat_api_key, Some(None));
    assert_eq!(cleared.chat_base_url, Some(None));
    assert_eq!(cleared.input_price_per_million, Some(None));

    let set: SettingsPatchInput = serde_json::from_str(
        r#"{"chat_api_key":"sk","chat_base_url":"https://api.example.test/v1","input_price_per_million":0.15}"#,
    )
    .unwrap();
    assert_eq!(set.chat_api_key, Some(Some("sk".to_string())));
    assert_eq!(
        set.chat_base_url,
        Some(Some("https://api.example.test/v1".to_string()))
    );
    assert_eq!(set.input_price_per_million, Some(Some(0.15)));
}

#[test]
fn validate_external_url_requires_network_url_without_credentials() {
    assert!(validate_external_url("https://github.com/tauri-apps/tauri").is_ok());
    assert!(validate_external_url("https:github.com/tauri-apps/tauri").is_err());
    assert!(validate_external_url("https://user@example.test/path").is_err());
    assert!(validate_external_url("https://user:secret@example.test/path").is_err());
    assert!(validate_external_url("mailto:security@example.test").is_err());
}

#[test]
fn model_download_job_event_common_fields_are_centralized() {
    let source = include_str!("local_embedding_events.rs");
    let production_source = source.split("#[cfg(test)]").next().unwrap_or(source);
    let repeated_target_field_count = production_source
        .matches("target_type: Some(\"local_embedding_model\".to_string())")
        .count();

    assert_eq!(repeated_target_field_count, 1);
}

#[test]
fn non_empty_trims_whitespace() {
    assert_eq!(non_empty(Some("  value  ")), Some("value"));
    assert_eq!(non_empty(Some("   ")), None);
    assert_eq!(non_empty(None), None);
}

#[test]
fn embedded_github_oauth_config_returns_only_the_compiled_pair() {
    let source = include_str!("oauth_config.rs");

    assert!(source.contains(
        "embedded_github_oauth_config_from_pair(GITHUB_CLIENT_ID, GITHUB_CLIENT_SECRET)"
    ));
}

#[test]
fn embedded_github_oauth_config_pair_requires_both_values() {
    assert_eq!(embedded_github_oauth_config_from_pair(None, None), None);
    assert_eq!(
        embedded_github_oauth_config_from_pair(Some("fixture-client-id"), None),
        None
    );
    assert_eq!(
        embedded_github_oauth_config_from_pair(None, Some("fixture-client-secret")),
        None
    );

    assert_eq!(
        embedded_github_oauth_config_from_pair(
            Some("fixture-client-id"),
            Some("fixture-client-secret"),
        ),
        Some(EmbeddedGitHubOAuthConfig {
            client_id: "fixture-client-id",
            client_secret: "fixture-client-secret",
        })
    );
}

#[test]
fn embedded_github_oauth_config_debug_redacts_fixture_secret() {
    let config = EmbeddedGitHubOAuthConfig {
        client_id: "fixture-client-id",
        client_secret: "fixture-client-secret",
    };
    let debug = format!("{config:?}");

    assert!(debug.contains("<redacted>"));
    assert!(!debug.contains("fixture-client-secret"));
}

#[test]
fn web_oauth_architecture_keeps_credentials_and_pkce_in_the_backend() {
    let commands = include_str!("../commands.rs");
    let lib = include_str!("../lib.rs");
    let login = include_str!("oauth_login.rs");
    let config = include_str!("oauth_config.rs");
    let web_oauth = include_str!("../github/web_oauth.rs");

    assert!(commands.contains("mod oauth_callback"));
    assert!(login.contains("accept_github_callback"));
    assert!(login.contains("GitHubWebOAuthClient"));
    for required in [
        "client_secret",
        "redirect_uri",
        "code_verifier",
        "code_challenge",
    ] {
        assert!(web_oauth.contains(required), "missing {required}");
    }
    assert!(config.contains("GITHUB_CLIENT_SECRET"));
    assert!(!config.contains("OFFICIAL_GITHUB_CLIENT_ID"));
    assert!(!config.contains("embedded_github_client_id"));
    let removed_login_handlers = [
        ["complete", "github", "login"].join("_"),
        ["cancel", "github", "login"].join("_"),
    ];
    for handler in &removed_login_handlers {
        assert!(!commands.contains(handler));
        assert!(!lib.contains(handler));
    }

    let frontend_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("src-tauri has a workspace parent")
        .join("frontend/src");
    let mut frontend_sources = Vec::new();
    collect_source_files(&frontend_root, &mut frontend_sources);
    for source_path in frontend_sources {
        let source = fs::read_to_string(&source_path)
            .unwrap_or_else(|_| panic!("frontend source is unreadable: {}", source_path.display()));
        for sensitive_field in frontend_forbidden_fields() {
            assert!(
                !source.contains(&sensitive_field),
                "frontend source contains {sensitive_field}: {}",
                source_path.display()
            );
        }
    }
}

#[test]
fn device_flow_sources_are_absent() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let legacy_file = ["device", "login.rs"].join("_");
    for path in [
        manifest_dir.join("src/github").join(legacy_file),
        manifest_dir.join("src/github/oauth.rs"),
        manifest_dir.join("tests/github_oauth_tests.rs"),
    ] {
        assert!(
            !path.exists(),
            "obsolete Device Flow source remains: {path:?}"
        );
    }
}

#[test]
fn active_rust_sources_have_no_device_flow_remnants() {
    let rust_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut rust_sources = Vec::new();
    collect_rust_source_files(&rust_root, &mut rust_sources);

    for source_path in rust_sources {
        let source = fs::read_to_string(&source_path)
            .unwrap_or_else(|_| panic!("Rust source is unreadable: {}", source_path.display()));
        for marker in device_flow_markers() {
            assert!(
                !source.contains(&marker),
                "Rust source contains {marker}: {}",
                source_path.display()
            );
        }
    }
}

#[test]
fn distribution_files_document_web_oauth_build_inputs() {
    let env_example = include_str!("../../../.env.example");
    for key in [
        "STARTOOLS_GITHUB_CLIENT_ID",
        "STARTOOLS_GITHUB_CLIENT_SECRET",
    ] {
        let assignment = format!("{key}=");
        let exported_assignment = format!("export {key}=");
        let matches = env_example
            .lines()
            .filter(|line| {
                let trimmed = line.trim_start();
                trimmed.starts_with(&assignment) || trimmed.starts_with(&exported_assignment)
            })
            .collect::<Vec<_>>();
        let is_single_empty_placeholder =
            matches.first().copied() == Some(assignment.as_str()) && matches.len() == 1;
        assert!(
            is_single_empty_placeholder,
            "{key} must appear once as an empty placeholder; value redacted"
        );
    }

    let gitignore = include_str!("../../../.gitignore");
    let gitignore_lines = gitignore.lines().collect::<Vec<_>>();
    let env_wildcard = gitignore_lines
        .iter()
        .position(|line| *line == ".env.*")
        .expect(".gitignore must ignore .env.*");
    let env_example_exception = gitignore_lines
        .iter()
        .position(|line| *line == "!.env.example")
        .expect(".gitignore must explicitly allow .env.example");
    assert!(env_example_exception > env_wildcard);

    let release_workflow = include_str!("../../../.github/workflows/release.yml");
    let workflow_lines = release_workflow.lines().collect::<Vec<_>>();
    let build_step_start = workflow_lines
        .iter()
        .position(|line| *line == "      - name: Build Tauri bundle")
        .expect("release workflow must contain the Build Tauri bundle step");
    let build_step_end = workflow_lines[build_step_start + 1..]
        .iter()
        .position(|line| line.starts_with("      - name:"))
        .map_or(workflow_lines.len(), |offset| build_step_start + 1 + offset);
    let build_step = &workflow_lines[build_step_start..build_step_end];
    let env_start = build_step
        .iter()
        .position(|line| line.trim() == "env:")
        .expect("Build Tauri bundle must have an env block");
    let build_env = build_step[env_start + 1..]
        .iter()
        .take_while(|line| line.starts_with("          "))
        .map(|line| line.trim())
        .collect::<Vec<_>>();
    for (key, mapping) in [
        (
            "STARTOOLS_GITHUB_CLIENT_ID",
            "STARTOOLS_GITHUB_CLIENT_ID: ${{ secrets.STARTOOLS_GITHUB_CLIENT_ID }}",
        ),
        (
            "STARTOOLS_GITHUB_CLIENT_SECRET",
            "STARTOOLS_GITHUB_CLIENT_SECRET: ${{ secrets.STARTOOLS_GITHUB_CLIENT_SECRET }}",
        ),
    ] {
        let repository_secret_reference = format!("secrets.{key}");
        assert!(
            release_workflow
                .matches(&repository_secret_reference)
                .count()
                == 1,
            "release workflow must reference the {key} repository Secret exactly once"
        );
        assert!(
            build_env.iter().filter(|line| **line == mapping).count() == 1,
            "Build Tauri bundle must map the {key} repository Secret exactly once"
        );
    }

    let contributing = include_str!("../../../CONTRIBUTING.md");
    let readme = include_str!("../../../README.md");
    let readme_zh_cn = include_str!("../../../README.zh-CN.md");
    let manual_validation = include_str!("../../../docs/release/manual-validation.md");

    for (name, source, contracts) in [
        (
            "README.md",
            readme,
            &[
                "Copy-Item .env.example .env",
                "STARTOOLS_GITHUB_CLIENT_ID",
                "STARTOOLS_GITHUB_CLIENT_SECRET",
                "http://127.0.0.1/github/oauth/callback",
                "Process environment variables override",
                "release build must receive both OAuth variables",
                "must each use their own OAuth App",
                "Revoke and replace any Client Secret",
            ][..],
        ),
        (
            "README.zh-CN.md",
            readme_zh_cn,
            &[
                "Copy-Item .env.example .env",
                "STARTOOLS_GITHUB_CLIENT_ID",
                "STARTOOLS_GITHUB_CLIENT_SECRET",
                "http://127.0.0.1/github/oauth/callback",
                "进程环境变量会覆盖",
                "release 构建都必须",
                "同时提供两个 OAuth 变量",
                "必须各自使用自己的 OAuth App",
                "都必须撤销并替换",
            ][..],
        ),
        (
            "CONTRIBUTING.md",
            contributing,
            &[
                "Copy-Item .env.example .env",
                "STARTOOLS_GITHUB_CLIENT_ID",
                "STARTOOLS_GITHUB_CLIENT_SECRET",
                "http://127.0.0.1/github/oauth/callback",
                "Process environment variables override",
                "release build must receive both OAuth variables",
                "Official releases use the official project's OAuth App",
                "fork maintainers must create and configure their own OAuth App",
                "Revoke and replace any Client Secret",
            ][..],
        ),
        (
            "docs/release/manual-validation.md",
            manual_validation,
            &[
                "GitHub Web OAuth",
                "http://127.0.0.1/github/oauth/callback",
                "Deny authorization",
                "at least five minutes",
                "Click GitHub sign-in repeatedly",
                "Restart the app",
                "Run a real Star sync",
                "reauthorization is requested",
                "local library remain present",
                "legacy plaintext columns are empty or NULL",
                "both values match",
                "WebView payloads, logs",
                "Client Secret",
            ][..],
        ),
    ] {
        let normalized = source
            .replace(['*', '`'], "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for (contract_index, contract) in contracts.iter().enumerate() {
            assert!(
                normalized.contains(contract),
                "{name} is missing documentation contract {}",
                contract_index + 1
            );
        }
    }

    assert!(!manual_validation.contains("GitHub Device Flow"));
}

fn collect_source_files(directory: &std::path::Path, files: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(directory)
        .unwrap_or_else(|_| panic!("source directory is unreadable: {}", directory.display()));
    for entry in entries {
        let entry = entry.unwrap_or_else(|_| {
            panic!(
                "source directory entry is unreadable: {}",
                directory.display()
            )
        });
        let path = entry.path();
        if path.is_dir() {
            collect_source_files(&path, files);
        } else if matches!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("ts")
                | Some("tsx")
                | Some("js")
                | Some("jsx")
                | Some("mjs")
                | Some("cjs")
                | Some("mts")
                | Some("cts")
                | Some("json")
                | Some("css")
                | Some("html")
                | Some("svg")
        ) {
            files.push(path);
        }
    }
}

fn collect_rust_source_files(directory: &std::path::Path, files: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(directory).unwrap_or_else(|_| {
        panic!(
            "Rust source directory is unreadable: {}",
            directory.display()
        )
    });
    for entry in entries {
        let entry = entry.unwrap_or_else(|_| {
            panic!(
                "Rust source directory entry is unreadable: {}",
                directory.display()
            )
        });
        let path = entry.path();
        if path.is_dir() {
            collect_rust_source_files(&path, files);
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
            files.push(path);
        }
    }
}

fn frontend_forbidden_fields() -> Vec<String> {
    vec![
        "client_secret".to_string(),
        "code_verifier".to_string(),
        "access_token".to_string(),
        "github_token".to_string(),
        ["device", "code"].join("_"),
        ["complete", "github", "login"].join("_"),
        ["cancel", "github", "login"].join("_"),
        ["GitHub", "Device"].concat(),
        ["GitHub", "Device", "Login", "Dialog"].concat(),
        ["device", "flow", "disabled"].join("_"),
        ["login", "device"].join("."),
    ]
}

fn device_flow_markers() -> Vec<String> {
    vec![
        ["device", "code"].join("_"),
        ["device", "login"].join("_"),
        ["device", "flow", "disabled"].join("_"),
        ["GitHub", "Device"].concat(),
        ["complete", "github", "login"].join("_"),
        ["cancel", "github", "login"].join("_"),
        ["login", "device"].join("."),
        ["GitHub", "Device", "Login", "Store"].concat(),
        ["Pending", "GitHub", "Login"].concat(),
        ["GitHub", "Poll", "Wait", "Outcome"].concat(),
        ["GitHub", "Device", "Code"].concat(),
        ["GitHub", "Device", "Token", "Poll"].concat(),
        ["GitHub", "Device", "Flow", "Error"].concat(),
        ["GitHub", "Device", "Flow", "Error", "Kind"].concat(),
        ["GitHub", "OAuth", "Client"].concat(),
    ]
}

#[test]
fn settings_patch_ignores_removed_github_authorization_fields() {
    let patch: SettingsPatchInput = serde_json::from_str(
        r#"{
            "github_client_id":"replacement-client-id",
            "github_client_secret":"replacement-client-value",
            "github_token":"replacement-controller-value",
            "active_account_id":99,
            "chat_model":"updated-model"
        }"#,
    )
    .unwrap();
    let merged = merge_settings_patch(
        Some(AppSettings {
            github_client_id: Some("legacy-client-id".to_string()),
            github_client_secret: Some("legacy-client-value".to_string()),
            github_token: Some("persisted-controller-value".to_string()),
            active_account_id: Some(7),
            chat_provider: Some("provider".to_string()),
            chat_base_url: None,
            chat_api_key: None,
            chat_model: Some("previous-model".to_string()),
            embedding_provider: None,
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: None,
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        }),
        patch,
    );

    assert_eq!(merged.github_client_id.as_deref(), Some("legacy-client-id"));
    assert_eq!(merged.github_client_secret, None);
    assert_eq!(
        merged.github_token.as_deref(),
        Some("persisted-controller-value")
    );
    assert_eq!(merged.active_account_id, Some(7));
    assert_eq!(merged.chat_model.as_deref(), Some("updated-model"));
}

#[tokio::test]
async fn request_sync_payload_rejects_duplicate_manual_sync_requests() {
    let db = Db::in_memory().await.unwrap();
    let supervisor = SyncSupervisor::new(db);
    supervisor.set_current_run_id_for_test(Some(42)).await;

    let payload = request_sync_payload(&supervisor, SyncTriggerSource::Manual)
        .await
        .unwrap();

    assert!(!payload.accepted);
    assert_eq!(payload.current_run_id, Some(42));
    assert_eq!(payload.job_id.as_deref(), Some("sync:42"));
    assert_eq!(payload.message, "Sync is already running");
}

#[tokio::test]
async fn settings_payload_reports_secret_presence_without_secret_values() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        chat_api_key: Some("sk-live-secret".to_string()),
        chat_model: Some("gpt-test".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: Some("emb-secret".to_string()),
        embedding_model: Some("text-embedding-test".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload(&db).await.unwrap();

    assert!(payload.chat_api_key_set);
    assert!(payload.embedding_api_key_set);
    let json = serde_json::to_string(&payload).unwrap();
    assert!(!json.contains("sk-live-secret"));
    assert!(!json.contains("emb-secret"));
}

#[tokio::test]
async fn settings_storage_usage_reports_active_account_physical_sizes() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let sqlite_path = unique_temp_path("sqlite");
    let vector_path = unique_temp_path("vector");
    fs::create_dir_all(&vector_path).unwrap();
    fs::write(&sqlite_path, vec![0_u8; 512]).unwrap();
    fs::write(vector_path.join("part.bin"), vec![0_u8; 256]).unwrap();

    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
            active_account_id: Some(account_id),
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: None,
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: None,
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();

    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite",
        MountedAccountState::new(
            controller_db,
            account_id,
            account_db,
            sqlite_path.to_string_lossy().into_owned(),
            vector_path.to_string_lossy().into_owned(),
        ),
    );

    let payload = load_settings_payload_for_state(&state).await.unwrap();

    assert_eq!(payload.storage_usage.sqlite_bytes, 512);
    assert_eq!(payload.storage_usage.vector_bytes, 256);
    assert_eq!(payload.storage_usage.total_bytes, 768);

    fs::remove_file(sqlite_path).unwrap();
    fs::remove_dir_all(vector_path).unwrap();
}

#[tokio::test]
async fn mount_active_account_into_state_hot_swaps_controller_only_session() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let app_data_dir = unique_temp_path("hot-mount");
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
            active_account_id: Some(account_id),
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: None,
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: None,
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();

    let state = AppState::controller_only(controller_db.clone(), "controller.sqlite");

    assert!(state.mounted_account().is_none());

    mount_active_account_into_state(&state, &app_data_dir)
        .await
        .unwrap();

    let mounted = state.mounted_account().expect("mounted account");
    assert_eq!(mounted.account_id, account_id);
    assert!(mounted
        .sqlite_db_path
        .ends_with("accounts\\1000001\\app.sqlite"));
    assert!(mounted
        .vector_db_path
        .ends_with("accounts\\1000001\\vectors"));

    let _ = fs::remove_dir_all(&app_data_dir);
}
