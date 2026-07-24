pub mod activity;
pub mod activity_events;
pub mod ai;
pub mod analysis;
pub mod app_state;
pub mod commands;
pub mod domain;
pub mod error;
pub mod github;
pub mod http_client;
pub mod job_events;
pub mod search;
pub mod storage;
pub mod system;
pub mod tasks;

use std::{fs, sync::Arc};

use activity_events::TauriActivityEventSink;
use app_state::{AppState, MountedAccountState};
use error::AppResult;
use search::embedding_index_job::start_or_resume_unified_embedding_index_job;
use search::embedding_index_readiness::promote_active_embedding_model_if_strictly_ready;
use storage::{AppSettings, KeyringSecretStore};
use tasks::runner::{spawn_repository_analysis_worker, spawn_vector_index_worker};
use tauri::Manager;

#[cfg(any(debug_assertions, test))]
fn parse_bootstrap_account_config(
    user_id: Option<String>,
    login: Option<String>,
) -> Option<(i64, String)> {
    let user_id = user_id?.parse::<i64>().ok()?;
    if user_id <= 0 {
        return None;
    }
    let login = login?;
    if login.trim().is_empty() {
        return None;
    }
    Some((user_id, login))
}

#[cfg(debug_assertions)]
fn bootstrap_account_config_from_env() -> Option<(i64, String)> {
    parse_bootstrap_account_config(
        std::env::var("STARTOOLS_BOOTSTRAP_GITHUB_USER_ID").ok(),
        std::env::var("STARTOOLS_BOOTSTRAP_GITHUB_LOGIN").ok(),
    )
}

#[cfg(not(debug_assertions))]
fn bootstrap_account_config_from_env() -> Option<(i64, String)> {
    None
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_local_data_dir()?;
            fs::create_dir_all(&app_data_dir)?;

            let controller_db_path = app_data_dir.join("controller.sqlite");
            let controller_db = tauri::async_runtime::block_on(storage::Db::connect_controller(
                &controller_db_path,
            ))
            .map_err(|err| -> Box<dyn std::error::Error> { Box::new(err) })?;
            let secret_store = Arc::new(KeyringSecretStore::new());
            let controller_db = controller_db.with_secret_store(secret_store.clone());

            if let Some((bootstrap_user_id, bootstrap_login)) = bootstrap_account_config_from_env()
            {
                let bootstrap_paths = storage::account_bootstrap::bootstrap_account_storage(
                    &app_data_dir,
                    bootstrap_user_id,
                    &bootstrap_login,
                )
                .map_err(|err| -> Box<dyn std::error::Error> { Box::new(err) })?;
                tauri::async_runtime::block_on(
                    storage::account_bootstrap::seed_controller_from_account_storage_if_needed(
                        &controller_db,
                        &bootstrap_paths.account_sqlite_path,
                        bootstrap_user_id,
                        &bootstrap_login,
                    ),
                )
                .map_err(|err| -> Box<dyn std::error::Error> { Box::new(err) })?;
            }

            let mounted_account = tauri::async_runtime::block_on(async {
                let current_account = controller_db.current_account().await?;
                let Some(account) = current_account else {
                    return Ok::<Option<MountedAccountState>, crate::error::AppError>(None);
                };

                if account.github_user_id <= 0 {
                    return Ok(None);
                }

                let storage_paths = storage::repositories::ensure_account_storage_initialized(
                    &app_data_dir,
                    &account.github_user_id.to_string(),
                )
                .await?;
                let db = storage::Db::connect(&storage_paths.sqlite_path).await?;
                Ok(Some(MountedAccountState::new(
                    controller_db.clone(),
                    account.id,
                    db,
                    storage_paths.sqlite_path.to_string_lossy().into_owned(),
                    storage_paths.vector_path.to_string_lossy().into_owned(),
                )))
            })
            .map_err(|err| -> Box<dyn std::error::Error> { Box::new(err) })?;

            let state = if let Some(mounted_account) = mounted_account {
                AppState::try_with_mounted_account(
                    controller_db,
                    controller_db_path.to_string_lossy().into_owned(),
                    mounted_account,
                )
                .map_err(|err| -> Box<dyn std::error::Error> { Box::new(err) })?
            } else {
                AppState::try_controller_only(
                    controller_db,
                    controller_db_path.to_string_lossy().into_owned(),
                )
                .map_err(|err| -> Box<dyn std::error::Error> { Box::new(err) })?
            }
            .with_secret_store(secret_store);
            state.set_activity_event_sink(Arc::new(TauriActivityEventSink::new(
                app.handle().clone(),
            )));
            state.set_job_event_sink(Arc::new(job_events::TauriJobEventSink::new(
                app.handle().clone(),
            )));
            let startup_state = state.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) =
                    commands::recover_interrupted_model_download_jobs(&startup_state.controller_db)
                        .await
                {
                    eprintln!("recover model download jobs failed: {error}");
                }
                if let Some(account) = startup_state.mounted_account() {
                    if let Err(error) = account.sync_supervisor.recover_interrupted_runs().await {
                        eprintln!("recover sync runs failed: {error}");
                    }
                    if let Err(error) = recover_embedding_index_jobs(&startup_state).await {
                        eprintln!("recover embedding index jobs failed: {error}");
                    }
                    if should_request_startup_sync(&startup_state).await {
                        if let Err(error) = account
                            .sync_supervisor
                            .request_sync(storage::SyncTriggerSource::Startup)
                            .await
                        {
                            eprintln!("startup sync request skipped: {error}");
                        }
                    }
                }
                spawn_repository_analysis_worker(startup_state.clone());
                spawn_vector_index_worker(startup_state);
            });
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard,
            commands::get_job_center,
            commands::get_activity_center,
            commands::retry_failed_jobs,
            commands::retry_job_items,
            commands::clear_failed_jobs,
            commands::get_settings,
            commands::get_local_embedding_models,
            commands::get_local_embedding_model_install_progress,
            commands::save_settings,
            commands::start_embedding_index_build,
            commands::start_github_login,
            commands::sign_out_current_account,
            commands::purge_current_account_and_sign_out,
            commands::request_github_star_sync,
            commands::sync_github_stars,
            commands::test_chat_model,
            commands::install_local_embedding_model,
            commands::start_model_download,
            commands::delete_local_embedding_model,
            commands::analyze_repository,
            commands::open_external_url,
            commands::list_repositories,
            commands::get_repository_detail,
            commands::semantic_search,
            commands::run_ai_finder
        ])
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

async fn recover_embedding_index_jobs(state: &AppState) -> AppResult<()> {
    let Some(account) = state.mounted_account() else {
        return Ok(());
    };

    let jobs = account.db.resumable_embedding_index_jobs().await?;
    for job in jobs {
        let completed = start_or_resume_unified_embedding_index_job(
            &account.db,
            account.account_id,
            &job.embedding_provider,
            &job.embedding_model,
            job.embedding_dim,
            Some(state.job_event_sink()),
        )
        .await?;
        if completed {
            promote_active_embedding_model_if_strictly_ready(
                &state.controller_db,
                &account.db,
                &job.embedding_provider,
                &job.embedding_model,
            )
            .await?;
        }
    }

    Ok(())
}

async fn should_request_startup_sync(state: &AppState) -> bool {
    state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await
        .ok()
        .flatten()
        .as_ref()
        .is_some_and(settings_ready_for_repository_work)
}

fn settings_ready_for_repository_work(settings: &AppSettings) -> bool {
    let Some(chat_provider) = non_empty(settings.chat_provider.as_deref()) else {
        return false;
    };
    let chat_model_ready = non_empty(settings.chat_model.as_deref()).is_some();
    let chat_credentials_ready =
        chat_provider == "ollama" || non_empty(settings.chat_api_key.as_deref()).is_some();
    let Some(embedding_provider) = non_empty(settings.embedding_provider.as_deref()) else {
        return false;
    };
    let embedding_model_ready = non_empty(settings.embedding_model.as_deref()).is_some();
    let embedding_credentials_ready = embedding_provider == "local-fastembed"
        || non_empty(settings.embedding_api_key.as_deref()).is_some();

    chat_model_ready
        && chat_credentials_ready
        && embedding_model_ready
        && embedding_credentials_ready
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{parse_bootstrap_account_config, settings_ready_for_repository_work};
    use crate::storage::AppSettings;

    fn invoke_handler_source() -> &'static str {
        let source = include_str!("lib.rs");
        let start = source
            .find(".invoke_handler(tauri::generate_handler![")
            .expect("invoke handler is present");
        let after_start = &source[start..];
        let end = after_start
            .find("])\r\n        .plugin")
            .or_else(|| after_start.find("])\n        .plugin"))
            .expect("invoke handler end is present");
        &after_start[..end]
    }

    #[test]
    fn invoke_handler_registers_purge_current_account_command() {
        assert!(
            invoke_handler_source().contains("commands::purge_current_account_and_sign_out"),
            "purge_current_account_and_sign_out must be registered with Tauri"
        );
    }

    #[test]
    fn production_startup_does_not_embed_author_bootstrap_identity() {
        let source = include_str!("lib.rs");
        let hardcoded_login = [
            "BOOTSTRAP_ACCOUNT_GITHUB_LOGIN",
            ": &str = ",
            "\"nice",
            "tt\"",
        ]
        .concat();
        assert!(!source.contains(&hardcoded_login));
        assert!(!source.contains(&["11_865", "_868"].concat()));
        assert!(!source.contains(&["11865", "868"].concat()));
        assert!(!source.contains(&["nice", "tt"].concat()));
    }

    #[test]
    fn bootstrap_account_config_parses_valid_env_values() {
        assert_eq!(
            parse_bootstrap_account_config(Some("42".to_string()), Some("octocat".to_string())),
            Some((42, "octocat".to_string()))
        );
    }

    #[test]
    fn bootstrap_account_config_skips_missing_values() {
        assert_eq!(
            parse_bootstrap_account_config(None, Some("octocat".to_string())),
            None
        );
        assert_eq!(
            parse_bootstrap_account_config(Some("42".to_string()), None),
            None
        );
    }

    #[test]
    fn bootstrap_account_config_skips_invalid_user_id() {
        assert_eq!(
            parse_bootstrap_account_config(
                Some("not-an-id".to_string()),
                Some("octocat".to_string())
            ),
            None
        );
    }

    #[test]
    fn bootstrap_account_config_skips_non_positive_user_id() {
        assert_eq!(
            parse_bootstrap_account_config(Some("0".to_string()), Some("octocat".to_string())),
            None
        );
        assert_eq!(
            parse_bootstrap_account_config(Some("-42".to_string()), Some("octocat".to_string())),
            None
        );
    }

    #[test]
    fn bootstrap_account_config_skips_blank_login() {
        assert_eq!(
            parse_bootstrap_account_config(Some("42".to_string()), Some("   ".to_string())),
            None
        );
    }

    #[test]
    fn startup_sync_requires_chat_and_embedding_configuration() {
        let base = AppSettings {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
            active_account_id: Some(1),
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
        };
        assert!(!settings_ready_for_repository_work(&base));

        let configured = AppSettings {
            chat_provider: Some("openai-compatible".to_string()),
            chat_api_key: Some("sk-test".to_string()),
            chat_model: Some("gpt-test".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            ..base
        };
        assert!(settings_ready_for_repository_work(&configured));
    }

    #[test]
    fn startup_sync_allows_ollama_chat_without_api_key() {
        let settings = AppSettings {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
            active_account_id: Some(1),
            chat_provider: Some("ollama".to_string()),
            chat_base_url: Some("http://localhost:11434".to_string()),
            chat_api_key: None,
            chat_model: Some("qwen3.6:27b".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        };

        assert!(settings_ready_for_repository_work(&settings));
    }
}
