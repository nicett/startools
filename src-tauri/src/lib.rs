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

use std::fs;

use app_state::AppState;
use tasks::runner::spawn_repository_task_worker;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_local_data_dir()?;
            fs::create_dir_all(&app_data_dir)?;

            let db_path = app_data_dir.join("startools.sqlite");
            let vector_db_path = app_data_dir.join("startools-search.lancedb");
            let db = tauri::async_runtime::block_on(storage::Db::connect(&db_path))
                .map_err(|err| -> Box<dyn std::error::Error> { Box::new(err) })?;

            let state = AppState::new(
                db,
                db_path.to_string_lossy().into_owned(),
                vector_db_path.to_string_lossy().into_owned(),
            );
            spawn_repository_task_worker(state.clone());
            let startup_state = state.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = startup_state
                    .sync_supervisor
                    .recover_interrupted_runs()
                    .await
                {
                    eprintln!("recover sync runs failed: {error}");
                }
                if let Err(error) = startup_state
                    .sync_supervisor
                    .request_sync(storage::SyncTriggerSource::Startup)
                    .await
                {
                    eprintln!("startup sync request skipped: {error}");
                }
            });
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard,
            commands::get_task_center,
            commands::get_sync_center,
            commands::get_settings,
            commands::save_settings,
            commands::start_github_login,
            commands::request_github_star_sync,
            commands::sync_github_stars,
            commands::test_chat_model,
            commands::analyze_first_star,
            commands::analyze_repository,
            commands::list_repositories,
            commands::get_repository_detail,
            commands::semantic_search,
            commands::run_ai_finder
        ])
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
