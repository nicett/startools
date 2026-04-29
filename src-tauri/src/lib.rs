pub mod activity;
pub mod activity_events;
pub mod ai;
pub mod analysis;
pub mod app_state;
pub mod commands;
pub mod domain;
pub mod error;
pub mod github;
pub mod search;
pub mod storage;
pub mod system;
pub mod tasks;

use std::{fs, sync::Arc};

use activity_events::TauriActivityEventSink;
use app_state::{AppState, MountedAccountState};
use error::AppResult;
use search::embedding_index_job::start_or_resume_embedding_index_job;
use tasks::runner::spawn_repository_task_worker;
use tauri::Manager;

const BOOTSTRAP_ACCOUNT_GITHUB_USER_ID: i64 = 1000001;
const BOOTSTRAP_ACCOUNT_GITHUB_LOGIN: &str = "nicett";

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

            let bootstrap_paths = storage::account_bootstrap::bootstrap_account_storage(
                &app_data_dir,
                BOOTSTRAP_ACCOUNT_GITHUB_USER_ID,
                BOOTSTRAP_ACCOUNT_GITHUB_LOGIN,
            )
            .map_err(|err| -> Box<dyn std::error::Error> { Box::new(err) })?;
            tauri::async_runtime::block_on(
                storage::account_bootstrap::seed_controller_from_account_storage_if_needed(
                    &controller_db,
                    &bootstrap_paths.account_sqlite_path,
                    BOOTSTRAP_ACCOUNT_GITHUB_USER_ID,
                    BOOTSTRAP_ACCOUNT_GITHUB_LOGIN,
                ),
            )
            .map_err(|err| -> Box<dyn std::error::Error> { Box::new(err) })?;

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
                AppState::with_mounted_account(
                    controller_db,
                    controller_db_path.to_string_lossy().into_owned(),
                    mounted_account,
                )
            } else {
                AppState::controller_only(
                    controller_db,
                    controller_db_path.to_string_lossy().into_owned(),
                )
            };
            state.set_activity_event_sink(Arc::new(TauriActivityEventSink::new(
                app.handle().clone(),
            )));
            let startup_state = state.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(account) = startup_state.mounted_account() {
                    if let Err(error) = account.sync_supervisor.recover_interrupted_runs().await {
                        eprintln!("recover sync runs failed: {error}");
                    }
                    if let Err(error) = recover_embedding_index_jobs(&startup_state).await {
                        eprintln!("recover embedding index jobs failed: {error}");
                    }
                    if let Err(error) = account
                        .sync_supervisor
                        .request_sync(storage::SyncTriggerSource::Startup)
                        .await
                    {
                        eprintln!("startup sync request skipped: {error}");
                    }
                }
                spawn_repository_task_worker(startup_state);
            });
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard,
            commands::get_task_center,
            commands::clear_failed_repository_tasks,
            commands::retry_failed_repository_tasks,
            commands::get_sync_center,
            commands::get_activity_center,
            commands::get_settings,
            commands::get_local_embedding_models,
            commands::get_local_embedding_model_install_progress,
            commands::save_settings,
            commands::start_embedding_index_build,
            commands::start_github_login,
            commands::sign_out_current_account,
            commands::request_github_star_sync,
            commands::sync_github_stars,
            commands::test_chat_model,
            commands::install_local_embedding_model,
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
        let completed = start_or_resume_embedding_index_job(
            &account.db,
            &job.embedding_provider,
            &job.embedding_model,
            job.embedding_dim,
            Some(state.activity_event_sink()),
        )
        .await?;
        if completed {
            promote_active_embedding_model_if_desired(
                &state.controller_db,
                &job.embedding_provider,
                &job.embedding_model,
            )
            .await?;
        }
    }

    Ok(())
}

async fn promote_active_embedding_model_if_desired(
    settings_db: &storage::Db,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<()> {
    let settings = settings_db.get_settings().await?;
    let desired_matches = settings.as_ref().is_some_and(|settings| {
        settings.embedding_provider.as_deref() == Some(embedding_provider)
            && settings.embedding_model.as_deref() == Some(embedding_model)
    });

    if desired_matches {
        settings_db
            .set_active_embedding_model(embedding_provider, embedding_model)
            .await?;
    }

    Ok(())
}
