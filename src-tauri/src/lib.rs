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

use std::{fs, path::Path, sync::Arc};

use activity_events::TauriActivityEventSink;
use app_state::{AppState, MountedAccountState};
use error::AppResult;
use search::embedding_index_job::start_or_resume_unified_embedding_index_job;
use search::embedding_index_readiness::promote_active_embedding_model_if_strictly_ready;
use storage::{
    secrets::{account_secret_key, secret_key_for, SecretKind},
    AppSettings, Db, KeyringSecretStore, SecretStore,
};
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

async fn load_mounted_account_if_authorized(
    controller_db: &Db,
    app_data_dir: &Path,
) -> AppResult<Option<MountedAccountState>> {
    let Some(account) = controller_db.current_account().await? else {
        return Ok(None);
    };
    if account.github_user_id <= 0 {
        return Ok(None);
    }

    let secret_store = controller_db.secret_store();
    let controller_token = secret_store
        .get_secret(&secret_key_for(None, "github_token"))
        .map_err(|_| {
            crate::error::AppError::Storage(
                "load controller GitHub session secret failed".to_string(),
            )
        })?;
    let Some(controller_token) = controller_token
        .as_deref()
        .filter(|token| !token.trim().is_empty())
    else {
        return Ok(None);
    };
    let account_token = secret_store
        .get_secret(&account_secret_key(account.id, SecretKind::GithubToken))
        .map_err(|_| {
            crate::error::AppError::Storage("load account GitHub session secret failed".to_string())
        })?;
    let Some(account_token) = account_token
        .as_deref()
        .filter(|token| !token.trim().is_empty())
    else {
        return Ok(None);
    };
    if controller_token != account_token {
        return Ok(None);
    }

    let storage_paths = storage::repositories::ensure_account_storage_initialized(
        app_data_dir,
        &account.github_user_id.to_string(),
    )
    .await?;
    let db = Db::connect(&storage_paths.sqlite_path).await?;
    Ok(Some(MountedAccountState::new(
        controller_db.clone(),
        account.id,
        db,
        storage_paths.sqlite_path.to_string_lossy().into_owned(),
        storage_paths.vector_path.to_string_lossy().into_owned(),
    )))
}

fn cleanup_legacy_github_client_secret(secret_store: &dyn SecretStore) {
    if secret_store
        .delete_secret(&secret_key_for(None, "github_client_secret"))
        .is_err()
    {
        eprintln!("legacy GitHub client secret cleanup failed");
    }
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
            cleanup_legacy_github_client_secret(secret_store.as_ref());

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

            let mounted_account = tauri::async_runtime::block_on(
                load_mounted_account_if_authorized(&controller_db, &app_data_dir),
            )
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
            commands::complete_github_login,
            commands::cancel_github_login,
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
    use super::{
        cleanup_legacy_github_client_secret, load_mounted_account_if_authorized,
        parse_bootstrap_account_config, settings_ready_for_repository_work,
    };
    use crate::{
        app_state::AppState,
        error::{AppError, AppResult},
        storage::{
            repositories::ensure_account_storage_initialized,
            secrets::{account_secret_key, secret_key_for, SecretKind},
            AppSettings, Db, InMemorySecretStore, JobStatus, SecretStore, SyncTriggerSource,
        },
    };
    use std::{
        fs,
        io::{Read, Write},
        net::{SocketAddr, TcpListener, TcpStream},
        path::{Path, PathBuf},
        sync::{Arc, Mutex},
        thread,
        time::Duration,
    };
    use url::Url;
    use uuid::Uuid;

    const TEST_GITHUB_USER_ID: i64 = 91;
    const TEST_GITHUB_TOKEN: &str = "task4-test-token";

    struct StartupFixture {
        app_data_dir: PathBuf,
        controller_db_path: PathBuf,
        controller_db: Db,
        secret_store: Arc<InMemorySecretStore>,
        account_id: i64,
        marker_path: PathBuf,
    }

    async fn startup_fixture(label: &str) -> StartupFixture {
        let app_data_dir = std::env::temp_dir().join(format!(
            "startools-task4-startup-{label}-{}",
            Uuid::new_v4()
        ));
        fs::create_dir_all(&app_data_dir).unwrap();
        let controller_db_path = app_data_dir.join("controller.sqlite");
        let secret_store = Arc::new(InMemorySecretStore::default());
        let controller_db = Db::connect_controller(&controller_db_path)
            .await
            .unwrap()
            .with_secret_store(secret_store.clone());
        let account_id = controller_db
            .upsert_account_identity(TEST_GITHUB_USER_ID, "octocat", TEST_GITHUB_TOKEN)
            .await
            .unwrap();
        controller_db
            .activate_github_session(account_id, TEST_GITHUB_TOKEN, secret_store.as_ref())
            .await
            .unwrap();
        let storage_paths =
            ensure_account_storage_initialized(&app_data_dir, &TEST_GITHUB_USER_ID.to_string())
                .await
                .unwrap();
        let marker_path = storage_paths.vector_path.join("preserved.marker");
        fs::write(&marker_path, b"preserved-library").unwrap();

        StartupFixture {
            app_data_dir,
            controller_db_path,
            controller_db,
            secret_store,
            account_id,
            marker_path,
        }
    }

    async fn assert_startup_identity_and_library_preserved(fixture: &StartupFixture) {
        assert_eq!(
            fixture
                .controller_db
                .current_account()
                .await
                .unwrap()
                .unwrap()
                .id,
            fixture.account_id
        );
        assert_eq!(
            fixture
                .controller_db
                .get_settings()
                .await
                .unwrap()
                .unwrap()
                .active_account_id,
            Some(fixture.account_id)
        );
        assert_eq!(
            fs::read(&fixture.marker_path).unwrap(),
            b"preserved-library"
        );
    }

    async fn remove_startup_fixture(fixture: StartupFixture) {
        fixture.controller_db.pool().close().await;
        remove_test_dir(&fixture.app_data_dir);
    }

    fn remove_test_dir(path: &Path) {
        for _ in 0..10 {
            match fs::remove_dir_all(path) {
                Ok(()) => return,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => thread::sleep(Duration::from_millis(25)),
            }
        }
        fs::remove_dir_all(path).unwrap();
    }

    #[derive(Default)]
    struct RecordingDeleteStore {
        inner: InMemorySecretStore,
        deleted_keys: Mutex<Vec<String>>,
        fail_delete: bool,
    }

    impl RecordingDeleteStore {
        fn failing() -> Self {
            Self {
                fail_delete: true,
                ..Self::default()
            }
        }
    }

    impl SecretStore for RecordingDeleteStore {
        fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
            self.inner.set_secret(key, value)
        }

        fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
            self.inner.get_secret(key)
        }

        fn delete_secret(&self, key: &str) -> AppResult<()> {
            self.deleted_keys.lock().unwrap().push(key.to_string());
            if self.fail_delete {
                return Err(AppError::Storage("injected cleanup failure".to_string()));
            }
            self.inner.delete_secret(key)
        }
    }

    struct TestServer {
        addr: SocketAddr,
        base_url: Url,
        handle: Option<thread::JoinHandle<()>>,
        response_count: usize,
    }

    impl TestServer {
        fn spawn(responses: Vec<String>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let response_count = responses.len();
            let base_url = Url::parse(&format!("http://{addr}")).unwrap();
            let handle = thread::spawn(move || {
                for body in responses {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut buffer = [0; 4096];
                    let _ = stream.read(&mut buffer).unwrap();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    stream.write_all(response.as_bytes()).unwrap();
                }
            });
            Self {
                addr,
                base_url,
                handle: Some(handle),
                response_count,
            }
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            for _ in 0..self.response_count {
                if let Ok(mut stream) =
                    TcpStream::connect_timeout(&self.addr, Duration::from_millis(50))
                {
                    let _ = stream.write_all(
                        b"GET /__drain HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
                    );
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
                    let mut buffer = [0; 128];
                    let _ = stream.read(&mut buffer);
                }
            }
            if let Some(handle) = self.handle.take() {
                handle.join().unwrap();
            }
        }
    }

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

    #[tokio::test]
    async fn startup_mounts_existing_account_when_both_tokens_match() {
        let fixture = startup_fixture("authorized").await;

        let mounted =
            load_mounted_account_if_authorized(&fixture.controller_db, &fixture.app_data_dir)
                .await
                .unwrap()
                .unwrap();

        assert_eq!(mounted.account_id, fixture.account_id);
        assert_eq!(
            Path::new(&mounted.sqlite_db_path).parent(),
            fixture.marker_path.parent().and_then(Path::parent)
        );
        mounted.db.pool().close().await;
        remove_startup_fixture(fixture).await;
    }

    #[tokio::test]
    async fn startup_missing_controller_token_preserves_account_and_library() {
        let fixture = startup_fixture("missing-controller").await;
        fixture
            .secret_store
            .delete_secret(&secret_key_for(None, "github_token"))
            .unwrap();

        let mounted =
            load_mounted_account_if_authorized(&fixture.controller_db, &fixture.app_data_dir)
                .await
                .unwrap();

        assert!(mounted.is_none());
        assert_startup_identity_and_library_preserved(&fixture).await;
        remove_startup_fixture(fixture).await;
    }

    #[tokio::test]
    async fn startup_missing_account_token_preserves_account_and_library() {
        let fixture = startup_fixture("missing-account").await;
        fixture
            .secret_store
            .delete_secret(&account_secret_key(
                fixture.account_id,
                SecretKind::GithubToken,
            ))
            .unwrap();

        let mounted =
            load_mounted_account_if_authorized(&fixture.controller_db, &fixture.app_data_dir)
                .await
                .unwrap();

        assert!(mounted.is_none());
        assert_startup_identity_and_library_preserved(&fixture).await;
        remove_startup_fixture(fixture).await;
    }

    #[tokio::test]
    async fn startup_mismatched_tokens_preserve_account_and_library() {
        let fixture = startup_fixture("mismatched").await;
        fixture
            .secret_store
            .set_secret(
                &secret_key_for(None, "github_token"),
                "different-test-token",
            )
            .unwrap();

        let mounted =
            load_mounted_account_if_authorized(&fixture.controller_db, &fixture.app_data_dir)
                .await
                .unwrap();

        assert!(mounted.is_none());
        assert_startup_identity_and_library_preserved(&fixture).await;
        remove_startup_fixture(fixture).await;
    }

    #[tokio::test]
    async fn startup_requires_exact_token_equality() {
        let fixture = startup_fixture("not-exact").await;
        fixture
            .secret_store
            .set_secret(&secret_key_for(None, "github_token"), " task4-test-token ")
            .unwrap();

        let mounted =
            load_mounted_account_if_authorized(&fixture.controller_db, &fixture.app_data_dir)
                .await
                .unwrap();

        assert!(mounted.is_none());
        assert_startup_identity_and_library_preserved(&fixture).await;
        remove_startup_fixture(fixture).await;
    }

    #[test]
    fn startup_cleanup_deletes_legacy_client_secret_key() {
        let store = RecordingDeleteStore::default();

        cleanup_legacy_github_client_secret(&store);

        assert_eq!(
            *store.deleted_keys.lock().unwrap(),
            vec![secret_key_for(None, "github_client_secret")]
        );
    }

    #[test]
    fn startup_cleanup_failure_is_nonfatal() {
        let store = RecordingDeleteStore::failing();

        cleanup_legacy_github_client_secret(&store);

        assert_eq!(store.deleted_keys.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn startup_restart_reuses_persisted_tokens_mounts_and_accepts_sync() {
        let fixture = startup_fixture("restart").await;
        let first_mounted =
            load_mounted_account_if_authorized(&fixture.controller_db, &fixture.app_data_dir)
                .await
                .unwrap()
                .unwrap();
        let first_sqlite_path = first_mounted.sqlite_db_path.clone();
        first_mounted.db.pool().close().await;
        fixture.controller_db.pool().close().await;

        let second_controller = Db::connect_controller(&fixture.controller_db_path)
            .await
            .unwrap()
            .with_secret_store(fixture.secret_store.clone());
        let second_mounted =
            load_mounted_account_if_authorized(&second_controller, &fixture.app_data_dir)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(second_mounted.sqlite_db_path, first_sqlite_path);
        assert_eq!(
            fixture
                .secret_store
                .get_secret(&secret_key_for(None, "github_token"))
                .unwrap()
                .as_deref(),
            Some(TEST_GITHUB_TOKEN)
        );
        assert_eq!(
            fixture
                .secret_store
                .get_secret(&account_secret_key(
                    fixture.account_id,
                    SecretKind::GithubToken,
                ))
                .unwrap()
                .as_deref(),
            Some(TEST_GITHUB_TOKEN)
        );

        let state = AppState::try_with_mounted_account(
            second_controller.clone(),
            fixture.controller_db_path.to_string_lossy().into_owned(),
            second_mounted,
        )
        .unwrap()
        .with_secret_store(fixture.secret_store.clone());
        let mounted = state.mounted_account().unwrap();
        let server = TestServer::spawn(vec![
            format!(r#"{{"id":{TEST_GITHUB_USER_ID},"login":"octocat"}}"#),
            format!(r#"{{"id":{TEST_GITHUB_USER_ID},"login":"octocat"}}"#),
            "[]".to_string(),
        ]);
        mounted
            .sync_supervisor
            .set_user_api_base_override_for_test(Some(server.base_url.clone()))
            .await;

        let accepted = mounted
            .sync_supervisor
            .request_sync(SyncTriggerSource::Manual)
            .await
            .unwrap();
        assert!(accepted.accepted);
        let job_id = format!("sync:{}", accepted.current_run_id.unwrap());
        for _ in 0..100 {
            let status = mounted.db.job_by_id(&job_id).await.unwrap().unwrap().status;
            if status != JobStatus::Running {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(
            mounted.db.job_by_id(&job_id).await.unwrap().unwrap().status,
            JobStatus::Succeeded
        );
        assert!(
            mounted
                .sync_supervisor
                .wait_until_idle_for_test(Duration::from_secs(10))
                .await
        );

        mounted.db.pool().close().await;
        second_controller.pool().close().await;
        drop(mounted);
        drop(state);
        drop(second_controller);
        drop(server);
        remove_test_dir(&fixture.app_data_dir);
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
