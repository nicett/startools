use super::external_url::validate_external_url;
use super::oauth_callback::{callback_locale, github_callback_html, github_callback_url_for_port};
use super::oauth_config::{resolve_github_oauth_credentials, EmbeddedGitHubOAuthConfig};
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
fn embedded_oauth_config_overrides_stored_credentials() {
    let resolved = resolve_github_oauth_credentials(
        Some(AppSettings {
            github_client_id: Some("Iv1.local".to_string()),
            github_client_secret: Some("ghs_local".to_string()),
            github_token: None,
            active_account_id: None,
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
        }),
        EmbeddedGitHubOAuthConfig {
            client_id: Some("Iv1.embedded"),
            client_secret: Some("ghs_embedded"),
        },
    );

    assert_eq!(
        resolved,
        Some(("Iv1.embedded".to_string(), "ghs_embedded".to_string()))
    );
}

#[test]
fn stored_oauth_credentials_remain_fallback_when_embedded_values_are_missing() {
    let resolved = resolve_github_oauth_credentials(
        Some(AppSettings {
            github_client_id: Some("Iv1.local".to_string()),
            github_client_secret: Some("ghs_local".to_string()),
            github_token: None,
            active_account_id: None,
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
        }),
        EmbeddedGitHubOAuthConfig {
            client_id: None,
            client_secret: None,
        },
    );

    assert_eq!(
        resolved,
        Some(("Iv1.local".to_string(), "ghs_local".to_string()))
    );
}

#[test]
fn callback_locale_maps_all_zh_variants_to_simplified_chinese() {
    assert_eq!(callback_locale(Some("zh-HK,zh;q=0.9")), "zh-CN");
    assert_eq!(callback_locale(Some("zh-TW")), "zh-CN");
}

#[test]
fn github_callback_url_uses_bound_listener_port() {
    assert_eq!(
        github_callback_url_for_port(49152),
        "http://127.0.0.1:49152/github/oauth/callback"
    );
}

#[test]
fn commands_oauth_startup_does_not_use_fixed_callback_port() {
    let source = include_str!("../commands.rs");
    assert!(!source.contains(&format!("{}{}", "GITHUB_CALLBACK_", "ADDR")));
    assert!(!source.contains(&format!("{}{}", ":38", "081")));
}

#[test]
fn callback_html_uses_localized_copy() {
    let zh_success = github_callback_html(true, Some("zh-CN"));
    let en_failure = github_callback_html(false, Some("en-US,en;q=0.8"));

    assert!(zh_success.contains("GitHub 登录完成"));
    assert!(zh_success.contains("可以返回 StarTools"));
    assert!(en_failure.contains("GitHub login failed"));
    assert!(en_failure.contains("Return to StarTools and try again."));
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
