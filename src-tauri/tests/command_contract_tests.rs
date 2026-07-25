use startools_lib::app_state::{resolve_account_storage_paths, AppState, MountedAccountState};
use startools_lib::commands::{
    analyze_repository_payload, cancel_github_login_payload, clear_failed_jobs_payload_for_state,
    complete_github_login_payload_with_clients, get_job_center_payload_for_state,
    get_repository_detail_payload, list_repositories_payload, load_dashboard_payload,
    load_settings_payload, load_settings_payload_with_storage_paths,
    load_settings_payload_with_storage_paths_and_local_embedding_data_dir,
    recover_interrupted_model_download_jobs, retry_failed_jobs_payload_for_state,
    retry_job_items_payload_for_state, run_ai_finder_command_payload_for_state,
    save_settings_payload_for_state,
    save_settings_payload_with_storage_paths_and_local_embedding_data_dir,
    semantic_search_payloads_for_state, start_embedding_index_build_job_payload_for_state,
    start_github_login_payload_with_client,
    start_model_download_payload_with_installer_and_renew_interval_for_test,
    start_model_download_payload_with_installer_for_test, AiFinderCandidatePayload, AiFinderInput,
    AiFinderPayload, AiFinderReasonGroupPayload, AnalyzeRepositoryPayload, ChatTestPayload,
    DashboardPayload, GitHubAuthorizationState, GitHubDeviceLoginStartPayload, JobCenterInput,
    LocalEmbeddingModelInstallProgressPayload, LocalEmbeddingModelPayload,
    LocalEmbeddingModelsPayload, RepositoryDetailPayload, RepositoryListInput,
    RepositoryListItemPayload, RepositoryListPayload, RetryJobItemsInput, SettingsPayload,
    SyncRequestPayload,
};
use startools_lib::error::{AppError, AppResult};
use startools_lib::github::GitHubOAuthClient;
use startools_lib::search::ai_finder::run_ai_finder_payload;
use startools_lib::search::local_embedding_runtime::local_embedding_cache_dir_from_data_dir;
use startools_lib::storage::repositories::ensure_account_storage_initialized;
use startools_lib::storage::search::{
    EmbeddingIndexJobInput, EmbeddingIndexJobStatus, RepoEmbeddingStatusInput,
    RepoEmbeddingStatusKind, VectorIndexStateInput, VectorIndexStatus,
};
use startools_lib::storage::secrets::{account_secret_key, secret_key_for, SecretKind};
use startools_lib::storage::{
    sync_runs::{NewSyncRun, SyncTriggerSource},
    Db, InMemorySecretStore, JobEventInput, JobInput, JobItemInput, JobKind, JobStage, JobStatus,
    RepositoryInput, SecretStore, SettingsInput, UsageInput,
};
use std::{
    fs,
    path::Path,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};
use url::Url;
use uuid::Uuid;

fn sample_repository_input(
    account_id: i64,
    github_id: i64,
    owner_login: &str,
    name: &str,
) -> RepositoryInput {
    RepositoryInput {
        account_id,
        github_id,
        name: name.to_string(),
        full_name: format!("{owner_login}/{name}"),
        owner_login: owner_login.to_string(),
        owner_type: None,
        description: Some("Star sync dashboard test".to_string()),
        topics: vec!["rust".to_string()],
        language: Some("Rust".to_string()),
        license: None,
        visibility: Some("public".to_string()),
        archived: Some(false),
        disabled: Some(false),
        is_fork: Some(false),
        default_branch: Some("main".to_string()),
        homepage: None,
        stargazers_count: 42,
        watchers_count: 42,
        forks_count: 7,
        open_issues_count: None,
        size: None,
        starred_at: None,
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-01-01T00:00:00Z".to_string()),
        pushed_at: None,
        has_issues: Some(true),
        has_discussions: Some(false),
        has_wiki: Some(true),
        has_pages: Some(false),
        html_url: format!("https://github.com/{owner_login}/{name}"),
        is_starred: true,
    }
}

#[test]
fn github_authorization_states_serialize_as_snake_case() {
    assert_eq!(
        serde_json::to_string(&GitHubAuthorizationState::Disconnected).unwrap(),
        r#""disconnected""#
    );
    assert_eq!(
        serde_json::to_string(&GitHubAuthorizationState::Connected).unwrap(),
        r#""connected""#
    );
    assert_eq!(
        serde_json::to_string(&GitHubAuthorizationState::ReauthorizationRequired).unwrap(),
        r#""reauthorization_required""#
    );
}

#[derive(Default)]
struct DeleteFailSecretStore {
    inner: InMemorySecretStore,
    fail_delete: AtomicBool,
}

#[derive(Default)]
struct AccountTokenReadFailSecretStore {
    inner: InMemorySecretStore,
    fail_account_token_reads: AtomicBool,
}

#[derive(Default)]
struct CountingControllerTokenReadStore {
    inner: InMemorySecretStore,
    controller_token_reads: AtomicUsize,
}

impl CountingControllerTokenReadStore {
    fn reset_controller_token_reads(&self) {
        self.controller_token_reads.store(0, Ordering::SeqCst);
    }
}

impl SecretStore for DeleteFailSecretStore {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
        self.inner.set_secret(key, value)
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        self.inner.get_secret(key)
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        if self.fail_delete.load(Ordering::SeqCst) {
            return Err(AppError::Storage(
                "injected secret delete failure".to_string(),
            ));
        }
        self.inner.delete_secret(key)
    }
}

impl SecretStore for CountingControllerTokenReadStore {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
        self.inner.set_secret(key, value)
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        if key == secret_key_for(None, "github_token") {
            self.controller_token_reads.fetch_add(1, Ordering::SeqCst);
        }
        self.inner.get_secret(key)
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        self.inner.delete_secret(key)
    }
}

fn unique_temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "startools-task4-contract-{label}-{}",
        Uuid::new_v4()
    ))
}

fn remove_dir_all_with_retries(path: impl AsRef<Path>) -> std::io::Result<()> {
    let path = path.as_ref();
    let mut last_error = None;
    for _ in 0..10 {
        match fs::remove_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(err) => {
                last_error = Some(err);
                thread::sleep(Duration::from_millis(25));
            }
        }
    }

    Err(last_error.expect("retry loop stores the last remove_dir_all error"))
}

fn write_runtime_catalog(app_data_dir: &std::path::Path, catalog_fixture: &str) {
    fs::create_dir_all(app_data_dir).unwrap();
    fs::write(
        app_data_dir.join("local-embedding-models.json"),
        catalog_fixture,
    )
    .unwrap();
}

async fn pending_embedding_job_item_count(db: &Db) -> i64 {
    sqlx::query_scalar::<_, i64>(
        r#"SELECT COUNT(*)
        FROM job_items
        WHERE kind = 'embedding_index'
          AND status = 'pending'"#,
    )
    .fetch_one(db.pool())
    .await
    .unwrap()
}

fn seed_installed_local_model(app_data_dir: &std::path::Path, model_id: &str) {
    let model_dir = local_embedding_cache_dir_from_data_dir(app_data_dir)
        .join(format!("models--{}", model_id.replace('/', "--")));
    let blobs_dir = model_dir.join("blobs");
    let snapshot_dir = model_dir.join("snapshots").join("revision-1");
    fs::create_dir_all(&blobs_dir).unwrap();
    fs::create_dir_all(&snapshot_dir).unwrap();
    fs::write(blobs_dir.join("blob-a"), [1_u8, 2, 3, 4]).unwrap();
    fs::write(snapshot_dir.join("model.onnx"), [5_u8, 6, 7, 8]).unwrap();
}

async fn device_code_server(
    verification_uri: &str,
) -> (
    GitHubOAuthClient,
    Arc<AtomicUsize>,
    tokio::task::JoinHandle<()>,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let endpoint = Url::parse(&format!("http://{address}/oauth")).unwrap();
    let request_count = Arc::new(AtomicUsize::new(0));
    let server_request_count = request_count.clone();
    let verification_uri = verification_uri.to_string();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = [0_u8; 4096];
        let _ = socket.read(&mut request).await.unwrap();
        server_request_count.fetch_add(1, Ordering::SeqCst);
        let body = format!(
            r#"{{"device_code":"device-secret","user_code":"ABCD-EFGH","verification_uri":"{verification_uri}","expires_in":900,"interval":5}}"#
        );
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(response.as_bytes()).await.unwrap();
    });
    (
        GitHubOAuthClient::with_endpoint_urls("Iv1.local".to_string(), endpoint.clone(), endpoint),
        request_count,
        server,
    )
}

async fn device_flow_sequence_server(
    bodies: Vec<String>,
) -> (
    GitHubOAuthClient,
    Url,
    Arc<AtomicUsize>,
    tokio::task::JoinHandle<()>,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let endpoint = Url::parse(&format!("http://{address}/")).unwrap();
    let request_count = Arc::new(AtomicUsize::new(0));
    let server_request_count = request_count.clone();
    let server = tokio::spawn(async move {
        for body in bodies {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0_u8; 4096];
            let _ = socket.read(&mut request).await.unwrap();
            server_request_count.fetch_add(1, Ordering::SeqCst);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        }
    });
    (
        GitHubOAuthClient::with_endpoint_urls(
            "Iv1.local".to_string(),
            endpoint.clone(),
            endpoint.clone(),
        ),
        endpoint,
        request_count,
        server,
    )
}

async fn device_login_state() -> AppState {
    let secret_store = InMemorySecretStore::shared();
    let db = Db::controller_in_memory()
        .await
        .unwrap()
        .with_secret_store(secret_store.clone());
    AppState::controller_only(db, ":memory:").with_secret_store(secret_store)
}

#[tokio::test]
async fn github_device_login_start_returns_safe_payload_and_reuses_live_session() {
    let state = device_login_state().await;
    let (client, request_count, server) =
        device_code_server("https://github.com/login/device").await;

    let first: GitHubDeviceLoginStartPayload =
        start_github_login_payload_with_client(&state, &client, |_| Ok(()))
            .await
            .unwrap();
    server.await.unwrap();
    let second = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
        .await
        .unwrap();

    assert_eq!(first, second);
    assert_eq!(request_count.load(Ordering::SeqCst), 1);
    let serialized = serde_json::to_string(&first).unwrap();
    assert!(!serialized.contains("device-secret"));
    assert!(!serialized.contains("access_token"));
    assert!(first.browser_opened);
}

#[tokio::test]
async fn github_device_login_browser_failure_keeps_device_session_usable() {
    let state = device_login_state().await;
    let (client, _, server) = device_code_server("https://github.com/login/device").await;

    let payload = start_github_login_payload_with_client(&state, &client, |_| {
        Err(AppError::Config("blocked".to_string()))
    })
    .await
    .unwrap();
    server.await.unwrap();

    assert!(!payload.browser_opened);
    assert!(!payload.user_code.is_empty());
    assert!(state
        .github_device_logins()
        .get(&payload.session_id)
        .is_some());
}

#[tokio::test]
async fn github_device_login_start_rejects_untrusted_verification_uri() {
    let state = device_login_state().await;
    let (client, _, server) = device_code_server("https://example.com/login/device").await;

    let error = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
        .await
        .unwrap_err();
    server.await.unwrap();

    assert_eq!(error.kind, "github_login_failed");
    assert!(!error.message.contains("example.com"));
}

#[tokio::test]
async fn github_device_login_completion_persists_mounts_and_returns_safe_identity() {
    let state = device_login_state().await;
    let app_data_dir = unique_temp_path("github-device-login-complete");
    let responses = vec![
        r#"{"device_code":"device-secret","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#.to_string(),
        r#"{"access_token":"access-token-secret","token_type":"bearer","scope":"read:user,user:email"}"#.to_string(),
        r#"{"id":701,"login":"octo"}"#.to_string(),
    ];
    let (client, api_base, request_count, server) = device_flow_sequence_server(responses).await;
    let start = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
        .await
        .unwrap();
    let completion_state = state.clone();
    let completion_client = client.clone();
    let completion_dir = app_data_dir.clone();
    let completion = tokio::spawn(async move {
        complete_github_login_payload_with_clients(
            &completion_state,
            &completion_dir,
            &start.session_id,
            &completion_client,
            api_base,
        )
        .await
    });

    tokio::task::yield_now().await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let payload = completion.await.unwrap().unwrap();
    server.await.unwrap();

    assert_eq!(payload.github_login, "octo");
    assert_eq!(request_count.load(Ordering::SeqCst), 3);
    assert_eq!(
        state
            .controller_db
            .current_account()
            .await
            .unwrap()
            .unwrap()
            .github_user_id,
        701
    );
    assert_eq!(
        state.mounted_account().unwrap().account_id,
        state
            .controller_db
            .current_account()
            .await
            .unwrap()
            .unwrap()
            .id
    );
    let serialized = serde_json::to_string(&payload).unwrap();
    assert!(!serialized.contains("device-secret"));
    assert!(!serialized.contains("access-token-secret"));

    if let Some(mounted) = state.mounted_account() {
        mounted.db.pool().close().await;
    }
    state.controller_db.pool().close().await;
    remove_dir_all_with_retries(&app_data_dir).unwrap();
}

#[tokio::test]
async fn github_device_login_cancel_is_idempotent_and_wakes_completion() {
    let state = device_login_state().await;
    let original_account_id = state
        .controller_db
        .upsert_account_identity(111, "original", "original-token")
        .await
        .unwrap();
    state
        .controller_db
        .activate_github_session(
            original_account_id,
            "original-token",
            state.secret_store.as_ref(),
        )
        .await
        .unwrap();
    let (client, _, server) = device_code_server("https://github.com/login/device").await;
    let start = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
        .await
        .unwrap();
    server.await.unwrap();
    let completion_state = state.clone();
    let completion_client = client.clone();
    let completion_session_id = start.session_id.clone();
    let completion = tokio::spawn(async move {
        complete_github_login_payload_with_clients(
            &completion_state,
            Path::new("unused"),
            &completion_session_id,
            &completion_client,
            Url::parse("http://127.0.0.1:9/").unwrap(),
        )
        .await
    });
    tokio::task::yield_now().await;

    assert!(cancel_github_login_payload(&state, &start.session_id).cancelled);
    assert!(!cancel_github_login_payload(&state, &start.session_id).cancelled);
    let error = tokio::time::timeout(Duration::from_secs(1), completion)
        .await
        .unwrap()
        .unwrap()
        .unwrap_err();
    assert_eq!(error.kind, "github_login_cancelled");
    assert_eq!(
        state
            .controller_db
            .current_account()
            .await
            .unwrap()
            .unwrap()
            .id,
        original_account_id
    );
}

#[tokio::test]
async fn github_device_login_completion_rejects_unknown_session() {
    let state = device_login_state().await;
    let endpoint = Url::parse("http://127.0.0.1:9/").unwrap();
    let client = GitHubOAuthClient::with_endpoint_urls(
        "Iv1.local".to_string(),
        endpoint.clone(),
        endpoint.clone(),
    );

    let error = complete_github_login_payload_with_clients(
        &state,
        Path::new("unused"),
        "unknown-session",
        &client,
        endpoint,
    )
    .await
    .unwrap_err();

    assert_eq!(error.kind, "github_login_failed");
}

#[tokio::test]
async fn github_device_login_denial_returns_stable_safe_error() {
    let state = device_login_state().await;
    let responses = vec![
        r#"{"device_code":"device-secret","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#.to_string(),
        r#"{"error":"access_denied"}"#.to_string(),
    ];
    let (client, api_base, _, server) = device_flow_sequence_server(responses).await;
    let start = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
        .await
        .unwrap();
    let completion_state = state.clone();
    let completion_client = client.clone();
    let completion = tokio::spawn(async move {
        complete_github_login_payload_with_clients(
            &completion_state,
            Path::new("unused"),
            &start.session_id,
            &completion_client,
            api_base,
        )
        .await
    });

    tokio::task::yield_now().await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let error = completion.await.unwrap().unwrap_err();
    server.await.unwrap();

    assert_eq!(error.kind, "github_login_denied");
    assert!(!error.message.contains("device-secret"));
}

#[tokio::test]
async fn github_device_login_completion_respects_pending_and_slow_down() {
    let state = device_login_state().await;
    let responses = vec![
        r#"{"device_code":"device-secret","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#.to_string(),
        r#"{"error":"authorization_pending"}"#.to_string(),
        r#"{"error":"slow_down"}"#.to_string(),
        r#"{"error":"access_denied"}"#.to_string(),
    ];
    let (client, api_base, request_count, server) = device_flow_sequence_server(responses).await;
    let start = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
        .await
        .unwrap();
    let completion_state = state.clone();
    let completion_client = client.clone();
    let completion = tokio::spawn(async move {
        complete_github_login_payload_with_clients(
            &completion_state,
            Path::new("unused"),
            &start.session_id,
            &completion_client,
            api_base,
        )
        .await
    });

    tokio::time::sleep(Duration::from_secs(5)).await;
    wait_for_request_count(&request_count, 2).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    wait_for_request_count(&request_count, 3).await;
    tokio::time::sleep(Duration::from_secs(9)).await;
    assert_eq!(request_count.load(Ordering::SeqCst), 3);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let error = completion.await.unwrap().unwrap_err();
    server.await.unwrap();

    assert_eq!(request_count.load(Ordering::SeqCst), 4);
    assert_eq!(error.kind, "github_login_denied");
}

#[tokio::test]
async fn github_device_login_expiry_stops_before_polling() {
    let state = device_login_state().await;
    let responses = vec![
        r#"{"device_code":"device-secret","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":4,"interval":5}"#.to_string(),
    ];
    let (client, api_base, request_count, server) = device_flow_sequence_server(responses).await;
    let start = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
        .await
        .unwrap();
    server.await.unwrap();
    tokio::time::pause();
    let completion_state = state.clone();
    let completion_client = client.clone();
    let completion = tokio::spawn(async move {
        complete_github_login_payload_with_clients(
            &completion_state,
            Path::new("unused"),
            &start.session_id,
            &completion_client,
            api_base,
        )
        .await
    });

    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_secs(4)).await;
    let error = completion.await.unwrap().unwrap_err();

    assert_eq!(error.kind, "github_login_expired");
    assert_eq!(request_count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn github_device_login_terminal_errors_have_stable_kinds() {
    let cases = [
        ("expired_token", "github_login_expired"),
        ("device_flow_disabled", "github_device_flow_disabled"),
        ("incorrect_client_credentials", "github_invalid_client"),
    ];
    let mut completions = Vec::new();
    let mut servers = Vec::new();
    for (oauth_error, expected_kind) in cases {
        let state = device_login_state().await;
        let responses = vec![
            r#"{"device_code":"device-secret","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#.to_string(),
            format!(r#"{{"error":"{oauth_error}"}}"#),
        ];
        let (client, api_base, _, server) = device_flow_sequence_server(responses).await;
        let start = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
            .await
            .unwrap();
        let completion_client = client.clone();
        completions.push((
            expected_kind,
            tokio::spawn(async move {
                complete_github_login_payload_with_clients(
                    &state,
                    Path::new("unused"),
                    &start.session_id,
                    &completion_client,
                    api_base,
                )
                .await
            }),
        ));
        servers.push(server);
    }

    tokio::time::sleep(Duration::from_secs(5)).await;
    for (expected_kind, completion) in completions {
        let error = completion.await.unwrap().unwrap_err();
        assert_eq!(error.kind, expected_kind);
        assert!(!error.message.contains("device-secret"));
    }
    for server in servers {
        server.await.unwrap();
    }
}

#[tokio::test]
async fn github_device_login_poll_network_failure_returns_safe_error() {
    let state = device_login_state().await;
    let (client, _, server) = device_code_server("https://github.com/login/device").await;
    let start = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
        .await
        .unwrap();
    server.await.unwrap();

    let error = complete_github_login_payload_with_clients(
        &state,
        Path::new("unused"),
        &start.session_id,
        &client,
        Url::parse("http://127.0.0.1:9/").unwrap(),
    )
    .await
    .unwrap_err();

    assert_eq!(error.kind, "github_login_network");
    assert!(!error.message.contains("device-secret"));
}

#[tokio::test]
async fn github_device_login_mount_failure_restores_previous_session() {
    let state = device_login_state().await;
    let original_account_id = state
        .controller_db
        .upsert_account_identity(111, "original", "original-token")
        .await
        .unwrap();
    state
        .controller_db
        .activate_github_session(
            original_account_id,
            "original-token",
            state.secret_store.as_ref(),
        )
        .await
        .unwrap();
    let invalid_app_data_dir = unique_temp_path("github-device-login-mount-failure");
    fs::write(&invalid_app_data_dir, b"not-a-directory").unwrap();
    let responses = vec![
        r#"{"device_code":"device-secret","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#.to_string(),
        r#"{"access_token":"replacement-token","token_type":"bearer","scope":"read:user,user:email"}"#.to_string(),
        r#"{"id":702,"login":"replacement"}"#.to_string(),
    ];
    let (client, api_base, _, server) = device_flow_sequence_server(responses).await;
    let start = start_github_login_payload_with_client(&state, &client, |_| Ok(()))
        .await
        .unwrap();

    let error = complete_github_login_payload_with_clients(
        &state,
        &invalid_app_data_dir,
        &start.session_id,
        &client,
        api_base,
    )
    .await
    .unwrap_err();
    server.await.unwrap();

    assert_eq!(error.kind, "github_login_storage");
    assert_eq!(
        state
            .controller_db
            .current_account()
            .await
            .unwrap()
            .unwrap()
            .id,
        original_account_id
    );
    assert_eq!(
        state
            .secret_store
            .get_secret(&secret_key_for(None, "github_token"))
            .unwrap()
            .as_deref(),
        Some("original-token")
    );
    let replacement = state
        .controller_db
        .account_by_github_user_id(702)
        .await
        .unwrap()
        .unwrap();
    assert!(state
        .secret_store
        .get_secret(&account_secret_key(replacement.id, SecretKind::GithubToken))
        .unwrap()
        .is_none());
    fs::remove_file(invalid_app_data_dir).unwrap();
}

async fn wait_for_request_count(request_count: &AtomicUsize, expected: usize) {
    for _ in 0..1_000 {
        if request_count.load(Ordering::SeqCst) >= expected {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("timed out waiting for request {expected}");
}

fn remove_sqlite_file_set(path: &std::path::Path) {
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(path.with_extension("sqlite-wal"));
    let _ = fs::remove_file(path.with_extension("sqlite-shm"));
}

fn sample_output(summary: &str, quality_score: i64) -> startools_lib::ai::RepoAnalysisOutput {
    startools_lib::ai::RepoAnalysisOutput {
        summary: summary.to_string(),
        domains: vec!["desktop".to_string()],
        tech_stack: vec!["Rust".to_string()],
        use_cases: vec!["desktop apps".to_string()],
        maturity: "mature".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score,
        activity_score: 91,
        risk_level: "low".to_string(),
        risk_notes: vec!["watch release notes".to_string()],
        adoption_suggestion: "Use for Rust desktop apps".to_string(),
        alternatives_or_related: vec!["Electron".to_string()],
        recommended_for: vec!["Rust teams".to_string()],
        not_recommended_for: vec!["No-Rust teams".to_string()],
    }
}

#[test]
fn dashboard_payload_serializes_with_all_frontend_keys() {
    let payload = DashboardPayload {
        collections_count: 2,
        repositories_count: 10,
        failed_tasks_count: 1,
        running_repositories_count: 3,
        pending_repositories_count: 4,
        failed_repositories_count: 5,
        recent_completed_tasks_count: 6,
        total_tokens: 1500,
        estimated_cost_usd: 0.006,
        github_login: Some("octo".to_string()),
        last_synced_at_ts: Some(1_776_506_400),
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "collections_count",
            "failed_repositories_count",
            "repositories_count",
            "failed_tasks_count",
            "github_login",
            "pending_repositories_count",
            "recent_completed_tasks_count",
            "last_synced_at_ts",
            "running_repositories_count",
            "total_tokens",
            "estimated_cost_usd",
        ])
    );
    assert_eq!(json["collections_count"], 2);
    assert_eq!(json["repositories_count"], 10);
    assert_eq!(json["failed_tasks_count"], 1);
    assert_eq!(json["running_repositories_count"], 3);
    assert_eq!(json["pending_repositories_count"], 4);
    assert_eq!(json["failed_repositories_count"], 5);
    assert_eq!(json["recent_completed_tasks_count"], 6);
    assert_eq!(json["total_tokens"], 1500);
    assert_eq!(json["estimated_cost_usd"], 0.006);
    assert_eq!(json["github_login"], "octo");
    assert_eq!(json["last_synced_at_ts"], 1_776_506_400);
}

#[tokio::test]
async fn job_center_payload_serializes_expected_keys() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_job(JobInput {
        id: "model-download:intfloat__multilingual-e5-small".to_string(),
        account_id: None,
        kind: JobKind::ModelDownload,
        status: JobStatus::Running,
        stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
        title: "Model download".to_string(),
        message: Some("Downloading model".to_string()),
        current_count: 50,
        total_count: 100,
        failed_count: 0,
        payload_json: serde_json::json!({"model_id":"intfloat/multilingual-e5-small"}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    let state = AppState::controller_only(db, "controller.sqlite".to_string());

    let payload = get_job_center_payload_for_state(&state, JobCenterInput { filter: None })
        .await
        .unwrap();
    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["overview"]["running_count"], 1);
    assert_eq!(
        json["items"][0]["job_id"],
        "model-download:intfloat__multilingual-e5-small"
    );
    assert_eq!(json["items"][0]["kind"], "model_download");
    assert_eq!(json["items"][0]["status"], "running");
    assert_eq!(json["items"][0]["progress"]["completed"], 50);
    assert_eq!(json["items"][0]["progress"]["total"], 100);
}

#[tokio::test]
async fn job_center_payload_includes_recent_job_events() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_job(JobInput {
        id: "repository-analysis:1".to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 9,
        total_count: 707,
        failed_count: 0,
        payload_json: serde_json::json!({"account_id":1}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.insert_job_event(JobEventInput {
        job_id: "repository-analysis:1".to_string(),
        item_id: Some("repository-analysis:1:repo:489".to_string()),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        message: Some("octo/example is being analyzed by the LLM".to_string()),
        current_count: Some(9),
        total_count: Some(707),
        error_message: None,
    })
    .await
    .unwrap();
    let state = AppState::controller_only(db, "controller.sqlite".to_string());

    let payload = get_job_center_payload_for_state(&state, JobCenterInput { filter: None })
        .await
        .unwrap();
    let json = serde_json::to_value(payload).unwrap();
    let event = &json["items"][0]["events"][0];

    assert_eq!(event["job_id"], "repository-analysis:1");
    assert_eq!(event["item_id"], "repository-analysis:1:repo:489");
    assert_eq!(event["kind"], "repository_analysis");
    assert_eq!(event["status"], "running");
    assert_eq!(event["stage"], "analysis_running_llm");
    assert_eq!(
        event["message"],
        "octo/example is being analyzed by the LLM"
    );
    assert_eq!(event["current_count"], 9);
    assert_eq!(event["total_count"], 707);
    assert!(event["error"].is_null());
}

#[tokio::test]
async fn job_center_payload_includes_mounted_account_jobs() {
    let controller_db = Db::in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    controller_db
        .upsert_job(JobInput {
            id: "model-download:intfloat__multilingual-e5-small".to_string(),
            account_id: None,
            kind: JobKind::ModelDownload,
            status: JobStatus::Running,
            stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
            title: "Model download".to_string(),
            message: Some("Downloading model".to_string()),
            current_count: 50,
            total_count: 100,
            failed_count: 0,
            payload_json: serde_json::json!({"model_id":"intfloat/multilingual-e5-small"}),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_job(JobInput {
            id: "repository-analysis:1".to_string(),
            account_id: Some(1),
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Running,
            stage: "analysis_running_llm".to_string(),
            title: "Repository analysis".to_string(),
            message: Some("Analyzing repositories".to_string()),
            current_count: 2,
            total_count: 10,
            failed_count: 0,
            payload_json: serde_json::json!({"account_id":1}),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db,
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            account_db.clone(),
            1,
            account_db,
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );

    let payload = get_job_center_payload_for_state(&state, JobCenterInput { filter: None })
        .await
        .unwrap();

    assert_eq!(payload.overview.running_count, 2);
    let job_ids = payload
        .items
        .iter()
        .map(|item| item.job_id.as_str())
        .collect::<Vec<_>>();
    assert!(job_ids.contains(&"model-download:intfloat__multilingual-e5-small"));
    assert!(job_ids.contains(&"repository-analysis:1"));
}

#[tokio::test]
async fn job_center_payload_includes_repository_job_item_counts_and_failures() {
    let controller_db = Db::in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    let failed_repo_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            801,
            "octo",
            "failed-repo",
        ))
        .await
        .unwrap();
    let running_repo_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            802,
            "octo",
            "running-repo",
        ))
        .await
        .unwrap();
    let pending_repo_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            803,
            "octo",
            "pending-repo",
        ))
        .await
        .unwrap();
    let succeeded_repo_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            804,
            "octo",
            "succeeded-repo",
        ))
        .await
        .unwrap();
    let job_id = format!("repository-analysis:{account_id}");
    account_db
        .upsert_job(JobInput {
            id: job_id.clone(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Waiting,
            stage: "analysis_waiting".to_string(),
            title: "Repository analysis".to_string(),
            message: Some("Paused after repeated AI errors".to_string()),
            current_count: 1,
            total_count: 4,
            failed_count: 1,
            payload_json: serde_json::json!({"account_id": account_id}),
            result_json: None,
            error_message: Some("model requires more system memory".to_string()),
        })
        .await
        .unwrap();
    for (repo_id, repo_name, status, error) in [
        (
            failed_repo_id,
            "octo/failed-repo",
            JobStatus::Failed,
            Some("model requires more system memory"),
        ),
        (
            running_repo_id,
            "octo/running-repo",
            JobStatus::Running,
            None,
        ),
        (
            pending_repo_id,
            "octo/pending-repo",
            JobStatus::Pending,
            None,
        ),
        (
            succeeded_repo_id,
            "octo/succeeded-repo",
            JobStatus::Succeeded,
            None,
        ),
    ] {
        account_db
            .upsert_job_item(JobItemInput {
                id: format!("{job_id}:repo:{repo_id}"),
                job_id: job_id.clone(),
                account_id: Some(account_id),
                kind: JobKind::RepositoryAnalysis,
                target_type: "repository".to_string(),
                target_id: repo_id.to_string(),
                target_label: Some(repo_name.to_string()),
                status,
                stage: "analysis_running_llm".to_string(),
                payload_json: serde_json::json!({"repository_id": repo_id}),
                result_json: None,
                error_message: error.map(str::to_string),
            })
            .await
            .unwrap();
    }
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            controller_db,
            account_id,
            account_db,
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );

    let payload = get_job_center_payload_for_state(&state, JobCenterInput { filter: None })
        .await
        .unwrap();
    let json = serde_json::to_value(payload).unwrap();
    let item = &json["items"][0];

    assert_eq!(item["job_id"], job_id);
    assert_eq!(item["succeeded_count"], 1);
    assert_eq!(item["failed_count"], 1);
    assert_eq!(item["running_count"], 1);
    assert_eq!(item["pending_count"], 1);
    assert_eq!(item["details"][0]["target_label"], "octo/failed-repo");
    assert_eq!(item["details"][0]["status"], "failed");
    assert_eq!(
        item["details"][0]["error"],
        "model requires more system memory"
    );
}

#[tokio::test]
async fn job_center_payload_includes_worker_summaries_and_failed_item_diagnostics() {
    let controller_db = Db::in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    let failed_repo_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            901,
            "octo",
            "failed-worker-repo",
        ))
        .await
        .unwrap();
    let running_repo_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            902,
            "octo",
            "running-worker-repo",
        ))
        .await
        .unwrap();
    let job_id = format!("repository-analysis:{account_id}");
    account_db
        .upsert_job(JobInput {
            id: job_id.clone(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Running,
            stage: "analysis_running_llm".to_string(),
            title: "Repository analysis".to_string(),
            message: Some("Analyzing repositories".to_string()),
            current_count: 0,
            total_count: 2,
            failed_count: 0,
            payload_json: serde_json::json!({"account_id": account_id}),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    for (repo_id, repo_name, status, error) in [
        (
            running_repo_id,
            "octo/running-worker-repo",
            JobStatus::Running,
            None,
        ),
        (
            failed_repo_id,
            "octo/failed-worker-repo",
            JobStatus::Failed,
            Some("llm failed while analyzing repository"),
        ),
    ] {
        account_db
            .upsert_job_item(JobItemInput {
                id: format!("{job_id}:repo:{repo_id}"),
                job_id: job_id.clone(),
                account_id: Some(account_id),
                kind: JobKind::RepositoryAnalysis,
                target_type: "repository".to_string(),
                target_id: repo_id.to_string(),
                target_label: Some(repo_name.to_string()),
                status,
                stage: "analysis_running_llm".to_string(),
                payload_json: serde_json::json!({"repository_id": repo_id}),
                result_json: status
                    .eq(&JobStatus::Failed)
                    .then(|| serde_json::json!({"error_kind": "llm"})),
                error_message: error.map(str::to_string),
            })
            .await
            .unwrap();
    }
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            controller_db,
            account_id,
            account_db,
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );

    let payload = get_job_center_payload_for_state(&state, JobCenterInput { filter: None })
        .await
        .unwrap();
    let json = serde_json::to_value(payload).unwrap();
    let worker = json["workers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|worker| worker["kind"] == "repository_analysis")
        .expect("repository analysis worker summary");

    assert_eq!(json["overview"]["failed_count"], 1);
    assert_eq!(worker["key"], "repository_analysis");
    assert_eq!(worker["kind"], "repository_analysis");
    assert_eq!(worker["label"], "Analysis Worker");
    assert_eq!(worker["status"], "running");
    assert_eq!(worker["stage"], "analysis_running_llm");
    assert_eq!(worker["queued_count"], worker["pending_count"]);
    assert_eq!(worker["last_updated_at"], worker["updated_at_ts"]);
    assert_eq!(worker["stale_after_seconds"], 300);
    assert_eq!(worker["failed_count"], 1);
    assert_eq!(worker["running_count"], 1);
    assert_eq!(worker["completed_count"], 0);
    assert_eq!(worker["succeeded_count"], 0);
    assert_eq!(worker["total_count"], 2);
    assert_eq!(
        worker["current_item"]["target_label"],
        "octo/running-worker-repo"
    );
    assert_eq!(worker["current_item"]["status"], "running");
    assert_eq!(worker["current_item"]["job_id"], job_id);
    assert_eq!(worker["current_item"]["kind"], "repository_analysis");
    assert_eq!(worker["current_item"]["attempt_count"], 0);
    assert_eq!(
        worker["current_item"]["payload_json"],
        serde_json::json!({"repository_id": running_repo_id})
    );
    assert_eq!(
        worker["current_item"]["result_json"],
        serde_json::Value::Null
    );

    assert_eq!(json["failed_items"].as_array().unwrap().len(), 1);
    assert_eq!(
        json["failed_items"][0]["target_label"],
        "octo/failed-worker-repo"
    );
    assert_eq!(json["failed_items"][0]["status"], "failed");
    assert_eq!(
        json["failed_items"][0]["error"],
        "llm failed while analyzing repository"
    );
    assert_eq!(json["failed_items"][0]["job_id"], job_id);
    assert_eq!(json["failed_items"][0]["kind"], "repository_analysis");
    assert_eq!(
        json["failed_items"][0]["payload_json"],
        serde_json::json!({"repository_id": failed_repo_id})
    );
    assert_eq!(
        json["failed_items"][0]["result_json"],
        serde_json::json!({"error_kind": "llm"})
    );
}

#[tokio::test]
async fn job_center_failed_filter_includes_running_jobs_with_failed_items() {
    let controller_db = Db::in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    let failed_repo_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            903,
            "octo",
            "failed-filter-repo",
        ))
        .await
        .unwrap();
    let running_repo_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            904,
            "octo",
            "running-filter-repo",
        ))
        .await
        .unwrap();
    let job_id = format!("repository-analysis:{account_id}");
    account_db
        .upsert_job(JobInput {
            id: job_id.clone(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Running,
            stage: "analysis_running_llm".to_string(),
            title: "Repository analysis".to_string(),
            message: Some("Analyzing repositories".to_string()),
            current_count: 0,
            total_count: 2,
            failed_count: 0,
            payload_json: serde_json::json!({"account_id": account_id}),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    for (repo_id, repo_name, status, error) in [
        (
            failed_repo_id,
            "octo/failed-filter-repo",
            JobStatus::Failed,
            Some("filtered failed item"),
        ),
        (
            running_repo_id,
            "octo/running-filter-repo",
            JobStatus::Running,
            None,
        ),
    ] {
        account_db
            .upsert_job_item(JobItemInput {
                id: format!("{job_id}:repo:{repo_id}"),
                job_id: job_id.clone(),
                account_id: Some(account_id),
                kind: JobKind::RepositoryAnalysis,
                target_type: "repository".to_string(),
                target_id: repo_id.to_string(),
                target_label: Some(repo_name.to_string()),
                status,
                stage: "analysis_running_llm".to_string(),
                payload_json: serde_json::json!({"repository_id": repo_id}),
                result_json: None,
                error_message: error.map(str::to_string),
            })
            .await
            .unwrap();
    }
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            controller_db,
            account_id,
            account_db,
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );

    let payload = get_job_center_payload_for_state(
        &state,
        JobCenterInput {
            filter: Some("failed".to_string()),
        },
    )
    .await
    .unwrap();
    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["items"].as_array().unwrap().len(), 1);
    assert_eq!(json["items"][0]["job_id"], job_id);
    assert_eq!(json["items"][0]["status"], "running");
    assert_eq!(json["items"][0]["failed_count"], 1);
    assert_eq!(json["failed_items"].as_array().unwrap().len(), 1);
    assert_eq!(
        json["failed_items"][0]["target_label"],
        "octo/failed-filter-repo"
    );
    assert_eq!(json["failed_items"][0]["error"], "filtered failed item");
}

#[tokio::test]
async fn job_center_worker_current_item_uses_running_item_even_when_details_are_truncated() {
    let controller_db = Db::in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    let running_repo_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            950,
            "octo",
            "visible-running-repo",
        ))
        .await
        .unwrap();
    let job_id = format!("repository-analysis:{account_id}");
    account_db
        .upsert_job(JobInput {
            id: job_id.clone(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Running,
            stage: "analysis_running_llm".to_string(),
            title: "Repository analysis".to_string(),
            message: Some("Analyzing repositories".to_string()),
            current_count: 0,
            total_count: 52,
            failed_count: 51,
            payload_json: serde_json::json!({"account_id": account_id}),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    for index in 0..51 {
        let repo_id = account_db
            .upsert_repository(sample_repository_input(
                account_id,
                1_000 + index,
                "octo",
                &format!("failed-detail-{index}"),
            ))
            .await
            .unwrap();
        account_db
            .upsert_job_item(JobItemInput {
                id: format!("{job_id}:repo:{repo_id}"),
                job_id: job_id.clone(),
                account_id: Some(account_id),
                kind: JobKind::RepositoryAnalysis,
                target_type: "repository".to_string(),
                target_id: repo_id.to_string(),
                target_label: Some(format!("octo/failed-detail-{index}")),
                status: JobStatus::Failed,
                stage: "analysis_failed".to_string(),
                payload_json: serde_json::json!({"repository_id": repo_id}),
                result_json: None,
                error_message: Some("failed before current item".to_string()),
            })
            .await
            .unwrap();
    }
    account_db
        .upsert_job_item(JobItemInput {
            id: format!("{job_id}:repo:{running_repo_id}"),
            job_id: job_id.clone(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            target_type: "repository".to_string(),
            target_id: running_repo_id.to_string(),
            target_label: Some("octo/visible-running-repo".to_string()),
            status: JobStatus::Running,
            stage: "analysis_running_llm".to_string(),
            payload_json: serde_json::json!({"repository_id": running_repo_id}),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            controller_db,
            account_id,
            account_db,
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );

    let payload = get_job_center_payload_for_state(&state, JobCenterInput { filter: None })
        .await
        .unwrap();
    let json = serde_json::to_value(payload).unwrap();
    let worker = json["workers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|worker| worker["kind"] == "repository_analysis")
        .expect("repository analysis worker summary");

    assert_eq!(json["items"][0]["details"].as_array().unwrap().len(), 50);
    assert_eq!(
        worker["current_item"]["target_label"],
        "octo/visible-running-repo"
    );
    assert_eq!(worker["current_item"]["status"], "running");
}

#[tokio::test]
async fn clear_failed_jobs_clears_failed_jobs_only() {
    let controller_db = Db::in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    account_db
        .upsert_job(JobInput {
            id: "repository-analysis:1".to_string(),
            account_id: Some(1),
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Failed,
            stage: "analysis_failed".to_string(),
            title: "Repository analysis".to_string(),
            message: Some("Repository analysis failed".to_string()),
            current_count: 0,
            total_count: 1,
            failed_count: 1,
            payload_json: serde_json::json!({"account_id":1}),
            result_json: None,
            error_message: Some("llm failed".to_string()),
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db,
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            account_db.clone(),
            1,
            account_db.clone(),
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );

    let payload = clear_failed_jobs_payload_for_state(&state).await.unwrap();

    assert_eq!(payload.affected_count, 1);
    let job = account_db
        .job_by_id("repository-analysis:1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, JobStatus::Cancelled);
}

#[tokio::test]
async fn retry_failed_jobs_requeues_failed_job_items_only() {
    let controller_db = Db::in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let job_id = "repository-analysis:1";
    account_db
        .upsert_job(JobInput {
            id: job_id.to_string(),
            account_id: Some(1),
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Failed,
            stage: "analysis_failed".to_string(),
            title: "Repository analysis".to_string(),
            message: Some("Repository analysis failed".to_string()),
            current_count: 0,
            total_count: 1,
            failed_count: 1,
            payload_json: serde_json::json!({"account_id":1}),
            result_json: None,
            error_message: Some("llm failed".to_string()),
        })
        .await
        .unwrap();
    account_db
        .upsert_job_item(JobItemInput {
            id: format!("{job_id}:repo:10"),
            job_id: job_id.to_string(),
            account_id: Some(1),
            kind: JobKind::RepositoryAnalysis,
            target_type: "repository".to_string(),
            target_id: "10".to_string(),
            target_label: Some("octo/repo".to_string()),
            status: JobStatus::Failed,
            stage: "analysis_failed".to_string(),
            payload_json: serde_json::json!({"repository_id":10}),
            result_json: None,
            error_message: Some("llm failed".to_string()),
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db,
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            account_db.clone(),
            1,
            account_db.clone(),
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );

    let payload = retry_failed_jobs_payload_for_state(&state).await.unwrap();

    assert_eq!(payload.affected_count, 1);
    let job = account_db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Running);
    assert_eq!(job.failed_count, 0);
    let items = account_db.job_items_for_job(job_id).await.unwrap();
    assert_eq!(items[0].status, JobStatus::Pending);
}

#[tokio::test]
async fn retry_job_items_requeues_selected_failed_items_only() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let job_id = format!("repository-analysis:{account_id}");
    db.upsert_job(JobInput {
        id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        title: "Repository analysis".to_string(),
        message: None,
        current_count: 0,
        total_count: 2,
        failed_count: 2,
        payload_json: serde_json::json!({}),
        result_json: None,
        error_message: Some("failed".to_string()),
    })
    .await
    .unwrap();
    let selected_id = format!("{job_id}:repo:1");
    let unselected_id = format!("{job_id}:repo:2");
    for (item_id, target_id) in [(&selected_id, "1"), (&unselected_id, "2")] {
        db.upsert_job_item(JobItemInput {
            id: item_id.clone(),
            job_id: job_id.clone(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            target_type: "repository".to_string(),
            target_id: target_id.to_string(),
            target_label: Some(format!("octo/repo-{target_id}")),
            status: JobStatus::Failed,
            stage: "analysis_failed".to_string(),
            payload_json: serde_json::json!({ "repository_id": target_id }),
            result_json: None,
            error_message: Some("OpenAI 500".to_string()),
        })
        .await
        .unwrap();
    }
    let state = AppState::with_mounted_account(
        db.clone(),
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            db.clone(),
            account_id,
            db.clone(),
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );

    let payload = retry_job_items_payload_for_state(
        &state,
        RetryJobItemsInput {
            item_ids: vec![selected_id.clone()],
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.affected_count, 1);
    let items = db.job_items_for_job(&job_id).await.unwrap();
    assert_eq!(
        items
            .iter()
            .find(|item| item.id == selected_id)
            .unwrap()
            .status,
        JobStatus::Pending
    );
    assert_eq!(
        items
            .iter()
            .find(|item| item.id == unselected_id)
            .unwrap()
            .status,
        JobStatus::Failed
    );
    let job = db.job_by_id(&job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Running);
    assert_eq!(job.failed_count, 1);
}

#[tokio::test]
async fn start_model_download_returns_job_before_installer_finishes() {
    let root = unique_temp_path("start-model-download-job");
    let state = AppState::controller_only(
        Db::controller_in_memory().await.unwrap(),
        root.join("controller.sqlite")
            .to_string_lossy()
            .into_owned(),
    )
    .with_local_embedding_data_dir(root.join("startools-data"));

    write_runtime_catalog(
        &root.join("startools-data"),
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Small","recommended":true}]}"#,
    );

    let payload = start_model_download_payload_with_installer_for_test(
        &state,
        "intfloat/multilingual-e5-small",
        |_model_id, _data_dir, _cache_dir| async move {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            Ok(())
        },
    )
    .await
    .unwrap();

    assert!(payload.accepted);
    assert_eq!(payload.status, "running");
    assert!(payload.job_id.contains("model-download"));

    let job = state
        .controller_db
        .job_by_id(&payload.job_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, JobStatus::Running);

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn locked_model_download_does_not_overwrite_existing_job_state() {
    let root = unique_temp_path("locked-model-download-job");
    let state = AppState::controller_only(
        Db::controller_in_memory().await.unwrap(),
        root.join("controller.sqlite")
            .to_string_lossy()
            .into_owned(),
    )
    .with_local_embedding_data_dir(root.join("startools-data"));
    write_runtime_catalog(
        &root.join("startools-data"),
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Small","recommended":true}]}"#,
    );
    let job_id = "model-download:intfloat__multilingual-e5-small";
    state
        .controller_db
        .upsert_job(JobInput {
            id: job_id.to_string(),
            account_id: None,
            kind: JobKind::ModelDownload,
            status: JobStatus::Failed,
            stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
            title: "Model download".to_string(),
            message: Some("Previous failure".to_string()),
            current_count: 0,
            total_count: 0,
            failed_count: 1,
            payload_json: serde_json::json!({}),
            result_json: None,
            error_message: Some("failed".to_string()),
        })
        .await
        .unwrap();
    assert!(state
        .controller_db
        .try_acquire_job_lock("model_download:intfloat__multilingual-e5-small", job_id)
        .await
        .unwrap());

    let payload = start_model_download_payload_with_installer_for_test(
        &state,
        "intfloat/multilingual-e5-small",
        |_model_id, _data_dir, _cache_dir| async move { Ok(()) },
    )
    .await
    .unwrap();

    assert!(!payload.accepted);
    let job = state
        .controller_db
        .job_by_id(job_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(job.message.as_deref(), Some("Previous failure"));
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn startup_recovery_cancels_interrupted_model_download_jobs() {
    let db = Db::controller_in_memory().await.unwrap();
    db.upsert_job(JobInput {
        id: "model-download:interrupted".to_string(),
        account_id: None,
        kind: JobKind::ModelDownload,
        status: JobStatus::Running,
        stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
        title: "Model download".to_string(),
        message: None,
        current_count: 5,
        total_count: 10,
        failed_count: 0,
        payload_json: serde_json::json!({}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    assert_eq!(
        recover_interrupted_model_download_jobs(&db).await.unwrap(),
        1
    );
    let job = db
        .job_by_id("model-download:interrupted")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, JobStatus::Cancelled);
}

#[tokio::test]
async fn model_download_heartbeat_renews_the_owned_lock() {
    let root = unique_temp_path("model-download-heartbeat");
    let state = AppState::controller_only(
        Db::controller_in_memory().await.unwrap(),
        root.join("controller.sqlite")
            .to_string_lossy()
            .into_owned(),
    )
    .with_local_embedding_data_dir(root.join("startools-data"));
    write_runtime_catalog(
        &root.join("startools-data"),
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Small","recommended":true}]}"#,
    );

    let payload = start_model_download_payload_with_installer_and_renew_interval_for_test(
        &state,
        "intfloat/multilingual-e5-small",
        std::time::Duration::from_millis(10),
        |_model_id, _data_dir, _cache_dir| async move {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            Ok(())
        },
    )
    .await
    .unwrap();
    sqlx::query("UPDATE job_locks SET expires_at_ts = unixepoch() + 1 WHERE job_id = ?1")
        .bind(&payload.job_id)
        .execute(state.controller_db.pool())
        .await
        .unwrap();

    tokio::time::sleep(std::time::Duration::from_millis(35)).await;
    let remaining_seconds: i64 =
        sqlx::query_scalar("SELECT expires_at_ts - unixepoch() FROM job_locks WHERE job_id = ?1")
            .bind(&payload.job_id)
            .fetch_one(state.controller_db.pool())
            .await
            .unwrap();
    assert!(remaining_seconds > 60);

    tokio::time::sleep(std::time::Duration::from_millis(90)).await;
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn start_embedding_index_build_returns_job_start_payload() {
    let root = unique_temp_path("start-embedding-index-job");
    let controller_db = Db::controller_in_memory().await.unwrap();
    let controller_account_id = controller_db
        .upsert_account_identity(1000001, "octo", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
            active_account_id: Some(controller_account_id),
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: None,
            chat_api_key: Some("chat-key".to_string()),
            chat_model: Some("gpt-4.1-mini".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    let repository_id = account_db
        .upsert_repository(sample_repository_input(account_id, 301, "octo", "repo"))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(repository_id, &sample_output("Indexed repository", 90))
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db.clone(),
            controller_account_id,
            account_db.clone(),
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    );

    let payload = start_embedding_index_build_job_payload_for_state(&state)
        .await
        .unwrap();

    assert!(payload.accepted);
    assert_eq!(payload.status, "running");
    assert_eq!(
        payload.job_id,
        "embedding-index:1:local-fastembed:intfloat__multilingual-e5-small"
    );
    let job = account_db
        .job_by_id(&payload.job_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.kind, JobKind::EmbeddingIndex);
    assert_eq!(job.status, JobStatus::Running);
    assert_eq!(job.total_count, 1);
    assert_eq!(pending_embedding_job_item_count(&account_db).await, 1);

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn activity_center_payload_serializes_expected_keys() {
    let payload = startools_lib::activity::ActivityCenterPayload {
        summary: startools_lib::activity::ActivitySummaryPayload {
            active_count: 2,
            failed_count: 1,
            primary_label: Some("Vector index 12 / 100".to_string()),
            primary_progress: Some(startools_lib::activity::ActivityProgressPayload {
                completed: 12,
                total: 100,
                label: "12 / 100".to_string(),
            }),
        },
        embedding: Some(startools_lib::activity::ActivityEmbeddingSummaryPayload {
            desired_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_model: Some("intfloat/multilingual-e5-small".to_string()),
            search_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_search_available: true,
            search_unavailable_reason: None,
            pending_promotion: true,
            progress: Some(startools_lib::activity::ActivityProgressPayload {
                completed: 12,
                total: 100,
                label: "12 / 100".to_string(),
            }),
        }),
        items: vec![startools_lib::activity::ActivityItemPayload {
            id: "embedding-index".to_string(),
            kind: "embedding_index".to_string(),
            title: "Vector index".to_string(),
            status: "running".to_string(),
            detail: "Indexing repositories for Multilingual E5 Base".to_string(),
            progress: Some(startools_lib::activity::ActivityProgressPayload {
                completed: 12,
                total: 100,
                label: "12 / 100".to_string(),
            }),
            severity: "info".to_string(),
            action: Some(startools_lib::activity::ActivityActionPayload {
                label: "Open settings".to_string(),
                target: "settings".to_string(),
                filter: None,
            }),
            updated_at_ts: Some(1_745_411_696),
        }],
        updated_at_ts: 1_745_411_700,
    };

    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["summary"]["active_count"], 2);
    assert_eq!(json["summary"]["failed_count"], 1);
    assert_eq!(json["summary"]["primary_label"], "Vector index 12 / 100");
    assert_eq!(json["summary"]["primary_progress"]["completed"], 12);
    assert_eq!(
        json["embedding"]["search_model"],
        "intfloat/multilingual-e5-small"
    );
    assert_eq!(json["embedding"]["pending_promotion"], true);
    assert_eq!(json["items"][0]["kind"], "embedding_index");
    assert_eq!(json["items"][0]["status"], "running");
    assert_eq!(json["items"][0]["action"]["target"], "settings");
    assert_eq!(json["updated_at_ts"], 1_745_411_700);
}

#[test]
fn sync_request_payload_serializes_singleton_response() {
    let payload = SyncRequestPayload {
        accepted: false,
        current_run_id: Some(42),
        job_id: Some("sync:42".to_string()),
        message: "Sync is already running".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["accepted"], false);
    assert_eq!(json["current_run_id"], 42);
    assert_eq!(json["job_id"], "sync:42");
    assert_eq!(json["message"], "Sync is already running");
}

#[test]
fn empty_settings_payload_serializes_with_all_frontend_keys() {
    let payload = SettingsPayload::empty();

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "chat_base_url",
            "chat_configured",
            "chat_api_key_set",
            "chat_model",
            "chat_provider",
            "embedding_api_key_set",
            "embedding_base_url",
            "embedding_configured",
            "embedding_model",
            "embedding_provider",
            "embedding_search",
            "active_embedding_model",
            "active_embedding_provider",
            "github_authorization_state",
            "github_configured",
            "input_price_per_million",
            "local_embedding_ready",
            "local_credentials_notice",
            "output_price_per_million",
            "storage_usage",
            "vector_index",
        ])
    );
    assert_eq!(json["github_configured"], false);
    assert_eq!(json["github_authorization_state"], "disconnected");
    assert_eq!(json["chat_provider"], serde_json::Value::Null);
    assert_eq!(json["chat_model"], serde_json::Value::Null);
    assert_eq!(json["chat_api_key_set"], false);
    assert_eq!(json["embedding_api_key_set"], false);
    assert!(object.get("chat_api_key").is_none());
    assert!(object.get("embedding_api_key").is_none());
    assert_eq!(json["chat_configured"], false);
    assert_eq!(json["chat_base_url"], serde_json::Value::Null);
    assert_eq!(json["embedding_provider"], serde_json::Value::Null);
    assert_eq!(json["embedding_model"], serde_json::Value::Null);
    assert_eq!(json["active_embedding_provider"], serde_json::Value::Null);
    assert_eq!(json["active_embedding_model"], serde_json::Value::Null);
    assert_eq!(json["embedding_configured"], false);
    assert_eq!(json["local_embedding_ready"], false);
    assert_eq!(json["embedding_base_url"], serde_json::Value::Null);
    assert_eq!(json["input_price_per_million"], serde_json::Value::Null);
    assert_eq!(json["output_price_per_million"], serde_json::Value::Null);
    assert!(json["local_credentials_notice"]
        .as_str()
        .unwrap()
        .contains("stored locally"));
    assert_eq!(json["storage_usage"]["sqlite_bytes"], 0);
    assert_eq!(json["storage_usage"]["vector_bytes"], 0);
    assert_eq!(json["storage_usage"]["total_bytes"], 0);
    assert!(json["storage_usage"]["calculated_at"].is_number());
    assert_eq!(json["vector_index"]["status"], "missing");
    assert_eq!(
        json["embedding_search"]["search_unavailable_reason"],
        "no_active_embedding_model"
    );
}

#[test]
fn settings_payload_serializes_ai_status_without_secrets() {
    let payload = SettingsPayload {
        github_configured: true,
        github_authorization_state: GitHubAuthorizationState::Connected,
        chat_provider: Some("openai-compatible".to_string()),
        chat_model: Some("gpt-4o-mini".to_string()),
        chat_api_key_set: true,
        embedding_api_key_set: true,
        chat_configured: true,
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_model: Some("text-embedding-3-small".to_string()),
        embedding_configured: true,
        local_embedding_ready: false,
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        active_embedding_provider: Some("openai-compatible".to_string()),
        active_embedding_model: Some("text-embedding-3-small".to_string()),
        input_price_per_million: Some(0.15),
        output_price_per_million: Some(0.60),
        local_credentials_notice: "Credentials are stored locally on this machine.".to_string(),
        storage_usage: startools_lib::commands::StorageUsagePayload {
            sqlite_bytes: 128,
            vector_bytes: 256,
            total_bytes: 384,
            calculated_at: 1_745_413_696,
        },
        vector_index: startools_lib::commands::VectorIndexPayload {
            status: "ready".to_string(),
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_model: Some("text-embedding-3-small".to_string()),
            indexed_repositories: 12,
            total_repositories: 12,
            last_error: None,
        },
        embedding_search: startools_lib::commands::EmbeddingSearchPayload {
            desired_provider: Some("openai-compatible".to_string()),
            desired_model: Some("text-embedding-3-small".to_string()),
            active_provider: Some("openai-compatible".to_string()),
            active_model: Some("text-embedding-3-small".to_string()),
            desired_index: startools_lib::commands::VectorIndexPayload {
                status: "ready".to_string(),
                embedding_provider: Some("openai-compatible".to_string()),
                embedding_model: Some("text-embedding-3-small".to_string()),
                indexed_repositories: 12,
                total_repositories: 12,
                last_error: None,
            },
            active_index: startools_lib::commands::VectorIndexPayload {
                status: "ready".to_string(),
                embedding_provider: Some("openai-compatible".to_string()),
                embedding_model: Some("text-embedding-3-small".to_string()),
                indexed_repositories: 12,
                total_repositories: 12,
                last_error: None,
            },
            active_search_available: true,
            search_provider: Some("openai-compatible".to_string()),
            search_model: Some("text-embedding-3-small".to_string()),
            search_unavailable_reason: None,
            pending_promotion: false,
        },
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();

    assert_eq!(json["github_configured"], true);
    assert_eq!(json["chat_provider"], "openai-compatible");
    assert_eq!(json["chat_model"], "gpt-4o-mini");
    assert_eq!(json["chat_api_key_set"], true);
    assert_eq!(json["embedding_api_key_set"], true);
    assert_eq!(json["chat_configured"], true);
    assert_eq!(json["chat_base_url"], "https://api.example.test/v1");
    assert_eq!(json["embedding_provider"], "openai-compatible");
    assert_eq!(json["embedding_configured"], true);
    assert_eq!(json["local_embedding_ready"], false);
    assert_eq!(json["embedding_base_url"], "https://api.example.test/v1");
    assert_eq!(json["input_price_per_million"], 0.15);
    assert_eq!(json["output_price_per_million"], 0.60);
    assert_eq!(
        json["local_credentials_notice"],
        "Credentials are stored locally on this machine."
    );
    assert_eq!(json["storage_usage"]["total_bytes"], 384);
    assert_eq!(json["vector_index"]["status"], "ready");
    assert!(object.get("chat_api_key").is_none());
    assert!(object.get("embedding_api_key").is_none());
}

#[test]
fn settings_payload_serializes_desired_and_active_embedding_models() {
    let payload = SettingsPayload {
        github_configured: true,
        github_authorization_state: GitHubAuthorizationState::Connected,
        chat_provider: None,
        chat_model: None,
        chat_api_key_set: false,
        embedding_api_key_set: false,
        chat_configured: false,
        chat_base_url: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_model: Some("BAAI/bge-m3".to_string()),
        embedding_configured: true,
        local_embedding_ready: true,
        embedding_base_url: None,
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
        local_credentials_notice: "Credentials are stored locally on this machine.".to_string(),
        storage_usage: startools_lib::commands::StorageUsagePayload {
            sqlite_bytes: 0,
            vector_bytes: 0,
            total_bytes: 0,
            calculated_at: 1,
        },
        vector_index: startools_lib::commands::VectorIndexPayload {
            status: "running".to_string(),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_model: Some("BAAI/bge-m3".to_string()),
            indexed_repositories: 3,
            total_repositories: 12,
            last_error: None,
        },
        embedding_search: startools_lib::commands::EmbeddingSearchPayload {
            desired_provider: Some("local-fastembed".to_string()),
            desired_model: Some("BAAI/bge-m3".to_string()),
            active_provider: Some("local-fastembed".to_string()),
            active_model: Some("intfloat/multilingual-e5-base".to_string()),
            desired_index: startools_lib::commands::VectorIndexPayload {
                status: "running".to_string(),
                embedding_provider: Some("local-fastembed".to_string()),
                embedding_model: Some("BAAI/bge-m3".to_string()),
                indexed_repositories: 3,
                total_repositories: 12,
                last_error: None,
            },
            active_index: startools_lib::commands::VectorIndexPayload {
                status: "completed".to_string(),
                embedding_provider: Some("local-fastembed".to_string()),
                embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
                indexed_repositories: 12,
                total_repositories: 12,
                last_error: None,
            },
            active_search_available: true,
            search_provider: Some("local-fastembed".to_string()),
            search_model: Some("intfloat/multilingual-e5-base".to_string()),
            search_unavailable_reason: None,
            pending_promotion: true,
        },
    };

    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["embedding_model"], "BAAI/bge-m3");
    assert_eq!(
        json["active_embedding_model"],
        "intfloat/multilingual-e5-base"
    );
    assert_eq!(json["vector_index"]["status"], "running");
}

#[test]
fn settings_payload_serializes_embedding_search_contract() {
    let payload = startools_lib::commands::SettingsPayload {
        github_configured: true,
        github_authorization_state: GitHubAuthorizationState::Connected,
        chat_provider: Some("openai-compatible".to_string()),
        chat_model: Some("qwen".to_string()),
        chat_api_key_set: false,
        embedding_api_key_set: false,
        chat_configured: true,
        chat_base_url: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        embedding_configured: true,
        local_embedding_ready: true,
        embedding_base_url: None,
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
        local_credentials_notice: "local".to_string(),
        storage_usage: startools_lib::commands::StorageUsagePayload::empty(),
        vector_index: startools_lib::commands::VectorIndexPayload {
            status: "running".to_string(),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            indexed_repositories: 3,
            total_repositories: 10,
            last_error: None,
        },
        embedding_search: startools_lib::commands::EmbeddingSearchPayload {
            desired_provider: Some("local-fastembed".to_string()),
            desired_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_provider: Some("local-fastembed".to_string()),
            active_model: Some("intfloat/multilingual-e5-small".to_string()),
            desired_index: startools_lib::commands::VectorIndexPayload {
                status: "running".to_string(),
                embedding_provider: Some("local-fastembed".to_string()),
                embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
                indexed_repositories: 3,
                total_repositories: 10,
                last_error: None,
            },
            active_index: startools_lib::commands::VectorIndexPayload {
                status: "completed".to_string(),
                embedding_provider: Some("local-fastembed".to_string()),
                embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
                indexed_repositories: 10,
                total_repositories: 10,
                last_error: None,
            },
            active_search_available: true,
            search_provider: Some("local-fastembed".to_string()),
            search_model: Some("intfloat/multilingual-e5-small".to_string()),
            search_unavailable_reason: None,
            pending_promotion: true,
        },
    };

    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(
        json["embedding_search"]["desired_model"],
        "intfloat/multilingual-e5-base"
    );
    assert_eq!(
        json["embedding_search"]["active_model"],
        "intfloat/multilingual-e5-small"
    );
    assert_eq!(json["embedding_search"]["active_search_available"], true);
    assert_eq!(json["embedding_search"]["pending_promotion"], true);
}

#[test]
fn chat_test_payload_serializes_expected_keys() {
    let payload = ChatTestPayload {
        provider: "openai-compatible".to_string(),
        model: "gpt-test".to_string(),
        message: "ok".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["provider"], "openai-compatible");
    assert_eq!(json["model"], "gpt-test");
    assert_eq!(json["message"], "ok");
}

#[test]
fn local_embedding_model_payload_serializes_expected_keys() {
    let payload = LocalEmbeddingModelPayload {
        id: "intfloat/multilingual-e5-small".to_string(),
        label: "Multilingual E5 Small".to_string(),
        recommended: true,
        installed: false,
        downloaded_bytes: 0,
        total_bytes: Some(487_352_505),
        selected: true,
    };

    let json = serde_json::to_value(payload).unwrap();
    let keys: std::collections::BTreeSet<_> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "downloaded_bytes",
            "id",
            "installed",
            "label",
            "recommended",
            "selected",
            "total_bytes",
        ])
    );
    assert_eq!(json["id"], "intfloat/multilingual-e5-small");
    assert_eq!(json["label"], "Multilingual E5 Small");
    assert_eq!(json["recommended"], true);
    assert_eq!(json["installed"], false);
    assert_eq!(json["downloaded_bytes"], 0);
    assert_eq!(json["total_bytes"], 487_352_505);
    assert_eq!(json["selected"], true);
}

#[test]
fn local_embedding_models_payload_serializes_expected_keys() {
    let payload = LocalEmbeddingModelsPayload {
        provider: "local-fastembed".to_string(),
        selected_model: Some("intfloat/multilingual-e5-small".to_string()),
        cache_dir: "C:/cache/fastembed-cache".to_string(),
        models: vec![LocalEmbeddingModelPayload {
            id: "intfloat/multilingual-e5-small".to_string(),
            label: "Multilingual E5 Small".to_string(),
            recommended: true,
            installed: true,
            downloaded_bytes: 1024,
            total_bytes: Some(487_352_505),
            selected: true,
        }],
    };

    let json = serde_json::to_value(payload).unwrap();
    let keys: std::collections::BTreeSet<_> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from(["cache_dir", "models", "provider", "selected_model"])
    );
    assert_eq!(json["provider"], "local-fastembed");
    assert_eq!(json["selected_model"], "intfloat/multilingual-e5-small");
    assert_eq!(json["cache_dir"], "C:/cache/fastembed-cache");
    assert!(json["models"].is_array());
    assert_eq!(json["models"][0]["installed"], true);
    assert_eq!(json["models"][0]["total_bytes"], 487_352_505);
}

#[test]
fn local_embedding_model_install_progress_payload_serializes_expected_keys() {
    let payload = LocalEmbeddingModelInstallProgressPayload {
        model_id: "intfloat/multilingual-e5-small".to_string(),
        installed: false,
        downloaded_bytes: 2048,
        total_bytes: Some(487_352_505),
    };

    let json = serde_json::to_value(payload).unwrap();
    let keys: std::collections::BTreeSet<_> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "downloaded_bytes",
            "installed",
            "model_id",
            "total_bytes",
        ])
    );
    assert_eq!(json["model_id"], "intfloat/multilingual-e5-small");
    assert_eq!(json["installed"], false);
    assert_eq!(json["downloaded_bytes"], 2048);
    assert_eq!(json["total_bytes"], 487_352_505);
}

#[test]
fn analyze_repository_payload_serializes_no_work_state() {
    let payload = AnalyzeRepositoryPayload {
        analyzed: false,
        repository_id: None,
        repository_full_name: None,
        summary: None,
        quality_score: None,
        risk_level: None,
        dashboard: DashboardPayload {
            collections_count: 0,
            repositories_count: 0,
            failed_tasks_count: 0,
            running_repositories_count: 0,
            pending_repositories_count: 0,
            failed_repositories_count: 0,
            recent_completed_tasks_count: 0,
            total_tokens: 0,
            estimated_cost_usd: 0.0,
            github_login: None,
            last_synced_at_ts: None,
        },
        message: "No unanalyzed starred repositories.".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["analyzed"], false);
    assert!(json["repository_id"].is_null());
    assert_eq!(json["message"], "No unanalyzed starred repositories.");
}

#[test]
fn repository_list_payload_serializes_expected_keys() {
    let payload = RepositoryListPayload {
        total: 1,
        repositories: vec![RepositoryListItemPayload {
            id: 7,
            full_name: "tauri-apps/tauri".to_string(),
            description: Some("Desktop apps".to_string()),
            primary_language: Some("Rust".to_string()),
            topics: vec!["desktop".to_string()],
            starred_at: Some("2026-04-01T00:00:00Z".to_string()),
            pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
            archived: false,
            analysis_status: "ready".to_string(),
            quality_score: Some(8),
            risk_level: Some("low".to_string()),
            ai_summary_snippet: Some("Rust desktop framework".to_string()),
        }],
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();
    let item = json["repositories"][0].as_object().unwrap();
    let item_keys: std::collections::BTreeSet<_> = item.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from(["repositories", "total"])
    );
    assert_eq!(
        item_keys,
        std::collections::BTreeSet::from([
            "ai_summary_snippet",
            "analysis_status",
            "archived",
            "description",
            "full_name",
            "id",
            "primary_language",
            "pushed_at",
            "quality_score",
            "risk_level",
            "starred_at",
            "topics",
        ])
    );
    assert_eq!(json["total"], 1);
    assert_eq!(json["repositories"][0]["full_name"], "tauri-apps/tauri");
    assert_eq!(json["repositories"][0]["analysis_status"], "ready");
    assert_eq!(json["repositories"][0]["topics"][0], "desktop");
}

#[test]
fn ai_finder_input_deserializes_frontend_payload_shape() {
    let input: AiFinderInput = serde_json::from_value(serde_json::json!({
        "query": "ui library",
        "clarificationAnswer": "framework-agnostic",
        "locale": "zh-HK"
    }))
    .unwrap();

    assert_eq!(input.query, "ui library");
    assert_eq!(
        input.clarification_answer.as_deref(),
        Some("framework-agnostic")
    );
    assert_eq!(input.locale.as_deref(), Some("zh-HK"));
}

#[test]
fn ai_finder_payload_serializes_expected_keys() {
    let payload = AiFinderPayload {
        search_mode: "basic".to_string(),
        primary_path_locale: Some("zh-CN".to_string()),
        query_expansion_used: true,
        expanded_query: Some("framework agnostic ui primitives components".to_string()),
        candidates: vec![AiFinderCandidatePayload {
            id: 7,
            full_name: "tauri-apps/tauri".to_string(),
            description: Some("Desktop apps".to_string()),
            primary_language: Some("Rust".to_string()),
            topics: vec!["desktop".to_string()],
            starred_at: Some("2026-04-01T00:00:00Z".to_string()),
            pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
            archived: false,
            analysis_status: "ready".to_string(),
            quality_score: Some(8),
            risk_level: Some("low".to_string()),
            ai_summary_snippet: Some("Rust desktop framework".to_string()),
            primary_reason: "Description match: desktop framework".to_string(),
            reason_groups: vec![AiFinderReasonGroupPayload {
                kind: "metadata".to_string(),
                reasons: vec!["description mentions 'desktop'".to_string()],
            }],
            score: 17,
        }],
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();
    let candidate = json["candidates"][0].as_object().unwrap();
    let candidate_keys: std::collections::BTreeSet<_> =
        candidate.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "candidates",
            "expanded_query",
            "primary_path_locale",
            "query_expansion_used",
            "search_mode",
        ])
    );
    assert_eq!(json["primary_path_locale"], "zh-CN");
    assert_eq!(
        candidate_keys,
        std::collections::BTreeSet::from([
            "ai_summary_snippet",
            "analysis_status",
            "archived",
            "description",
            "full_name",
            "id",
            "primary_reason",
            "primary_language",
            "pushed_at",
            "quality_score",
            "reason_groups",
            "risk_level",
            "score",
            "starred_at",
            "topics",
        ])
    );
    assert_eq!(json["query_expansion_used"], true);
    assert_eq!(
        json["expanded_query"],
        "framework agnostic ui primitives components"
    );
    assert_eq!(json["search_mode"], "basic");
    assert_eq!(json["candidates"][0]["full_name"], "tauri-apps/tauri");
    assert_eq!(
        json["candidates"][0]["primary_reason"],
        "Description match: desktop framework"
    );
    assert_eq!(
        json["candidates"][0]["reason_groups"][0]["kind"],
        "metadata"
    );
    assert_eq!(json["candidates"][0]["score"], 17);
}

#[test]
fn ai_finder_payload_deserializes_missing_optional_fields_with_defaults() {
    let payload: AiFinderPayload = serde_json::from_value(serde_json::json!({
        "search_mode": "basic",
        "candidates": []
    }))
    .unwrap();

    assert_eq!(payload.search_mode, "basic");
    assert!(payload.candidates.is_empty());
    assert_eq!(payload.primary_path_locale, None);
    assert!(!payload.query_expansion_used);
    assert_eq!(payload.expanded_query, None);
}

#[test]
fn repository_list_input_deserializes_partial_frontend_payload() {
    let input: RepositoryListInput = serde_json::from_value(serde_json::json!({
        "query": "tauri",
        "analysis_status": "ready"
    }))
    .unwrap();

    assert_eq!(input.query.as_deref(), Some("tauri"));
    assert_eq!(input.analysis_status.as_deref(), Some("ready"));
    assert!(input.languages.is_empty());
    assert!(input.topics.is_empty());
    assert_eq!(input.sort, None);
}

#[test]
fn repository_list_input_deserializes_frontend_camel_case_payload() {
    let input: RepositoryListInput = serde_json::from_value(serde_json::json!({
        "query": "tauri",
        "analysisStatus": "ready",
        "starredFrom": "2026-04-01T00:00:00Z",
        "starredTo": "2026-04-30T00:00:00Z",
        "pushedAfter": "2026-04-10T00:00:00Z",
        "languages": ["Rust"],
        "topics": ["desktop"],
        "archived": false,
        "sort": "recently_active"
    }))
    .unwrap();

    assert_eq!(input.analysis_status.as_deref(), Some("ready"));
    assert_eq!(input.starred_from.as_deref(), Some("2026-04-01T00:00:00Z"));
    assert_eq!(input.starred_to.as_deref(), Some("2026-04-30T00:00:00Z"));
    assert_eq!(input.pushed_after.as_deref(), Some("2026-04-10T00:00:00Z"));
    assert_eq!(input.languages, vec!["Rust"]);
    assert_eq!(input.topics, vec!["desktop"]);
    assert_eq!(input.archived, Some(false));
    assert_eq!(input.sort.as_deref(), Some("recently_active"));
}

#[test]
fn repository_detail_payload_serializes_expected_keys() {
    let payload = RepositoryDetailPayload {
        id: 7,
        github_id: 123456,
        name: "tauri".to_string(),
        full_name: "tauri-apps/tauri".to_string(),
        owner_login: "tauri-apps".to_string(),
        description: Some("Desktop apps".to_string()),
        topics: vec!["desktop".to_string()],
        primary_language: Some("Rust".to_string()),
        license: Some("MIT".to_string()),
        visibility: Some("public".to_string()),
        archived: false,
        disabled: false,
        is_fork: false,
        default_branch: Some("dev".to_string()),
        homepage: Some("https://tauri.app".to_string()),
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
        stars: 1000,
        watchers: 900,
        forks: 80,
        open_issues_count: 12,
        size: Some(42),
        starred_at: Some("2026-04-01T00:00:00Z".to_string()),
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-04-10T00:00:00Z".to_string()),
        pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
        has_issues: true,
        has_discussions: true,
        has_wiki: false,
        has_pages: true,
        analysis_status: "ready".to_string(),
        ai_summary: Some("Rust desktop framework".to_string()),
        analysis_updated_at_ts: Some(1_776_800_123),
        quality_score: Some(8),
        activity_score: Some(9),
        risk_level: Some("low".to_string()),
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();
    let keys: std::collections::BTreeSet<_> = object.keys().map(String::as_str).collect();

    assert_eq!(
        keys,
        std::collections::BTreeSet::from([
            "activity_score",
            "ai_summary",
            "analysis_status",
            "analysis_updated_at_ts",
            "archived",
            "created_at",
            "default_branch",
            "description",
            "disabled",
            "forks",
            "full_name",
            "github_id",
            "has_discussions",
            "has_issues",
            "has_pages",
            "has_wiki",
            "homepage",
            "html_url",
            "id",
            "is_fork",
            "license",
            "name",
            "open_issues_count",
            "owner_login",
            "primary_language",
            "pushed_at",
            "quality_score",
            "risk_level",
            "size",
            "starred_at",
            "stars",
            "topics",
            "updated_at",
            "visibility",
            "watchers",
        ])
    );
    assert_eq!(json["full_name"], "tauri-apps/tauri");
    assert_eq!(json["analysis_status"], "ready");
    assert_eq!(json["ai_summary"], "Rust desktop framework");
    assert_eq!(json["analysis_updated_at_ts"], 1_776_800_123);
}

#[tokio::test]
async fn dashboard_helper_returns_usage_totals_from_storage() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_settings(SettingsInput {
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
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "octo",
            "startools",
        ))
        .await
        .unwrap();
    db.upsert_job(JobInput {
        id: format!("repository-analysis:{account_id}"),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 0,
        total_count: 1,
        failed_count: 1,
        payload_json: serde_json::json!({ "account_id": account_id }),
        result_json: None,
        error_message: Some("analysis failed".to_string()),
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("repository-analysis:{account_id}:repo:{repository_id}"),
        job_id: format!("repository-analysis:{account_id}"),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: repository_id.to_string(),
        target_label: Some("octo/startools".to_string()),
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        payload_json: serde_json::json!({ "repository_id": repository_id }),
        result_json: None,
        error_message: Some("analysis failed".to_string()),
    })
    .await
    .unwrap();
    db.insert_usage(UsageInput {
        task_id: None,
        provider: "openai-compatible".to_string(),
        model: "gpt-test".to_string(),
        input_tokens: Some(1000),
        output_tokens: Some(500),
        total_tokens: Some(1500),
        raw_usage_json: None,
        input_price_per_million: Some(2.0),
        output_price_per_million: Some(8.0),
    })
    .await
    .unwrap();
    sqlx::query("UPDATE repositories SET synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 12:34:56")
        .bind(repository_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET last_synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 12:34:56")
        .bind(account_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.collections_count, 0);
    assert_eq!(payload.repositories_count, 1);
    assert_eq!(payload.failed_tasks_count, 1);
    assert_eq!(payload.total_tokens, 1500);
    assert_eq!(payload.estimated_cost_usd, 0.006);
    assert_eq!(payload.github_login.as_deref(), Some("octo"));
    assert_eq!(payload.last_synced_at_ts, Some(1_776_515_696));
}

#[tokio::test]
async fn dashboard_helper_scopes_account_fields_to_current_account() {
    let db = Db::in_memory().await.unwrap();
    let first_account_id = db.upsert_account("first", "token-1").await.unwrap();
    let second_account_id = db.upsert_account("second", "token-2").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-2".to_string()),
        active_account_id: Some(second_account_id),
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

    let first_repository_id = db
        .upsert_repository(sample_repository_input(
            first_account_id,
            101,
            "first",
            "legacy-repo",
        ))
        .await
        .unwrap();
    let second_repository_id = db
        .upsert_repository(sample_repository_input(
            second_account_id,
            201,
            "second",
            "current-repo",
        ))
        .await
        .unwrap();
    let second_repository_two_id = db
        .upsert_repository(sample_repository_input(
            second_account_id,
            202,
            "second",
            "current-repo-two",
        ))
        .await
        .unwrap();

    sqlx::query("UPDATE accounts SET updated_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 01:00:00")
        .bind(first_account_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET updated_at = ?1 WHERE id = ?2")
        .bind("2026-04-19 01:00:00")
        .bind(second_account_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE repositories SET synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-20 09:10:11")
        .bind(first_repository_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE repositories SET synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 12:34:56")
        .bind(second_repository_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE repositories SET synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-17 08:09:10")
        .bind(second_repository_two_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET last_synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-20 09:10:11")
        .bind(first_account_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET last_synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 12:34:56")
        .bind(second_account_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.github_login.as_deref(), Some("second"));
    assert_eq!(payload.repositories_count, 2);
    assert_eq!(payload.last_synced_at_ts, Some(1_776_515_696));
}

#[tokio::test]
async fn dashboard_failed_jobs_exclude_other_accounts_failed_repository_jobs() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: Some(alpha_id),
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

    let beta_repository_id = db
        .upsert_repository(sample_repository_input(beta_id, 201, "beta", "leaky-repo"))
        .await
        .unwrap();
    db.upsert_job(JobInput {
        id: "repository-analysis:beta".to_string(),
        account_id: Some(beta_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Repository analysis failed".to_string()),
        current_count: 0,
        total_count: 1,
        failed_count: 1,
        payload_json: serde_json::json!({ "account_id": beta_id }),
        result_json: None,
        error_message: Some("beta repo analysis failed".to_string()),
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("repository-analysis:beta:repo:{beta_repository_id}"),
        job_id: "repository-analysis:beta".to_string(),
        account_id: Some(beta_id),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: beta_repository_id.to_string(),
        target_label: Some("beta/leaky-repo".to_string()),
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        payload_json: serde_json::json!({ "repository_id": beta_repository_id }),
        result_json: None,
        error_message: Some("beta repo analysis failed".to_string()),
    })
    .await
    .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.github_login.as_deref(), Some("alpha"));
    assert_eq!(payload.failed_tasks_count, 0);
}

#[tokio::test]
async fn dashboard_counts_repository_job_items() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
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
    let running_repo_id = db
        .upsert_repository(sample_repository_input(account_id, 301, "alpha", "running"))
        .await
        .unwrap();
    let pending_repo_id = db
        .upsert_repository(sample_repository_input(account_id, 302, "alpha", "pending"))
        .await
        .unwrap();
    let failed_repo_id = db
        .upsert_repository(sample_repository_input(account_id, 303, "alpha", "failed"))
        .await
        .unwrap();
    let completed_repo_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            304,
            "alpha",
            "completed",
        ))
        .await
        .unwrap();

    db.upsert_job(JobInput {
        id: "repository-analysis:alpha".to_string(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 1,
        total_count: 4,
        failed_count: 1,
        payload_json: serde_json::json!({ "account_id": account_id }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    for (repo_id, status) in [
        (running_repo_id, JobStatus::Running),
        (pending_repo_id, JobStatus::Pending),
        (failed_repo_id, JobStatus::Failed),
        (completed_repo_id, JobStatus::Succeeded),
    ] {
        db.upsert_job_item(JobItemInput {
            id: format!("repository-analysis:alpha:repo:{repo_id}"),
            job_id: "repository-analysis:alpha".to_string(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            target_type: "repository".to_string(),
            target_id: repo_id.to_string(),
            target_label: Some(format!("alpha/{repo_id}")),
            status,
            stage: "analysis_pending".to_string(),
            payload_json: serde_json::json!({ "repository_id": repo_id }),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    }

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.running_repositories_count, 1);
    assert_eq!(payload.pending_repositories_count, 1);
    assert_eq!(payload.failed_repositories_count, 1);
    assert_eq!(payload.failed_tasks_count, 1);
    assert_eq!(payload.recent_completed_tasks_count, 1);
}

#[tokio::test]
async fn dashboard_reports_last_sync_even_when_current_account_has_zero_stars() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_settings(SettingsInput {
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
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 101, "octo", "old-star"))
        .await
        .unwrap();

    sqlx::query("UPDATE repositories SET is_starred = 0 WHERE id = ?1")
        .bind(repository_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET last_synced_at = ?1 WHERE id = ?2")
        .bind("2026-04-19 08:09:10")
        .bind(account_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.github_login.as_deref(), Some("octo"));
    assert_eq!(payload.repositories_count, 0);
    assert_eq!(payload.last_synced_at_ts, Some(1_776_586_150));
}

#[tokio::test]
async fn dashboard_uses_explicit_active_account_not_latest_updated_account() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: Some(alpha_id),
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

    sqlx::query("UPDATE accounts SET updated_at = CURRENT_TIMESTAMP WHERE id = ?1")
        .bind(beta_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(payload.github_login.as_deref(), Some("alpha"));
}

#[tokio::test]
async fn dashboard_is_empty_without_active_account() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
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
    })
    .await
    .unwrap();

    db.upsert_repository(sample_repository_input(account_id, 101, "alpha", "one"))
        .await
        .unwrap();

    let dashboard = load_dashboard_payload(&db).await.unwrap();

    assert_eq!(dashboard.github_login, None);
    assert_eq!(dashboard.repositories_count, 0);
    assert_eq!(dashboard.running_repositories_count, 0);
    assert_eq!(dashboard.pending_repositories_count, 0);
    assert_eq!(dashboard.failed_repositories_count, 0);
    assert_eq!(dashboard.failed_tasks_count, 0);
    assert_eq!(dashboard.recent_completed_tasks_count, 0);
}

#[tokio::test]
async fn repository_browse_detail_and_finder_scope_to_current_account() {
    let db = Db::in_memory().await.unwrap();
    let first_account_id = db.upsert_account("first", "token-1").await.unwrap();
    let second_account_id = db.upsert_account("second", "token-2").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-2".to_string()),
        active_account_id: Some(second_account_id),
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

    let mut legacy_repo = sample_repository_input(first_account_id, 101, "first", "legacy-ui");
    legacy_repo.description = Some("React UI component library from the old account".to_string());
    legacy_repo.topics = vec!["react".to_string(), "ui".to_string()];
    let legacy_repository_id = db.upsert_repository(legacy_repo).await.unwrap();

    let mut current_repo = sample_repository_input(second_account_id, 201, "second", "current-ui");
    current_repo.description =
        Some("React UI component library from the current account".to_string());
    current_repo.topics = vec!["react".to_string(), "ui".to_string()];
    let current_repository_id = db.upsert_repository(current_repo).await.unwrap();

    sqlx::query("UPDATE accounts SET updated_at = ?1 WHERE id = ?2")
        .bind("2026-04-18 01:00:00")
        .bind(first_account_id)
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET updated_at = ?1 WHERE id = ?2")
        .bind("2026-04-19 01:00:00")
        .bind(second_account_id)
        .execute(db.pool())
        .await
        .unwrap();

    let list = list_repositories_payload(&db, RepositoryListInput::default())
        .await
        .unwrap();
    assert_eq!(list.total, 1);
    assert_eq!(list.repositories[0].id, current_repository_id);
    assert_eq!(list.repositories[0].full_name, "second/current-ui");

    let legacy_detail = get_repository_detail_payload(&db, legacy_repository_id)
        .await
        .unwrap_err();
    assert!(legacy_detail
        .to_string()
        .contains(&format!("repository {legacy_repository_id} not found")));

    let current_detail = get_repository_detail_payload(&db, current_repository_id)
        .await
        .unwrap();
    assert_eq!(current_detail.full_name, "second/current-ui");

    let finder = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "react component".to_string(),
            clarification_answer: None,
            locale: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        finder
            .candidates
            .iter()
            .map(|candidate| candidate.id)
            .collect::<Vec<_>>(),
        vec![current_repository_id]
    );
}

#[tokio::test]
async fn repository_detail_helper_hydrates_repository_and_analysis_metadata() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_settings(SettingsInput {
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
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "octo",
            "startools",
        ))
        .await
        .unwrap();
    db.upsert_repo_analysis(
        repository_id,
        &sample_output("Repository browser backend", 89),
    )
    .await
    .unwrap();

    let payload = get_repository_detail_payload(&db, repository_id)
        .await
        .unwrap();

    assert_eq!(payload.id, repository_id);
    assert_eq!(payload.github_id, 101);
    assert_eq!(payload.full_name, "octo/startools");
    assert_eq!(payload.analysis_status, "ready");
    assert_eq!(
        payload.ai_summary.as_deref(),
        Some("Repository browser backend")
    );
    assert_eq!(payload.quality_score, Some(89));
    assert_eq!(payload.activity_score, Some(91));
    assert_eq!(payload.risk_level.as_deref(), Some("low"));
}

#[tokio::test]
async fn detail_and_analyze_helpers_error_when_repository_is_missing() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_settings(SettingsInput {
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

    let detail_error = get_repository_detail_payload(&db, 999).await.unwrap_err();
    let analyze_error = analyze_repository_payload(&db, 999).await.unwrap_err();

    assert!(detail_error
        .to_string()
        .contains("repository 999 not found"));
    assert!(analyze_error
        .to_string()
        .contains("repository 999 not found"));
}

#[tokio::test]
async fn analyze_repository_helper_enqueues_analysis_without_running_ai_inline() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_settings(SettingsInput {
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
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "octo",
            "startools",
        ))
        .await
        .unwrap();

    let payload = analyze_repository_payload(&db, repository_id)
        .await
        .unwrap();

    assert!(!payload.analyzed);
    assert_eq!(payload.repository_id, Some(repository_id));
    assert_eq!(
        payload.repository_full_name.as_deref(),
        Some("octo/startools")
    );
    assert_eq!(payload.message, "Repository analysis queued.");
    assert!(db.get_repo_analysis(repository_id).await.unwrap().is_none());

    let job_id = format!("repository-analysis:{account_id}");
    let job = db.job_by_id(&job_id).await.unwrap().unwrap();
    assert_eq!(job.kind, JobKind::RepositoryAnalysis);
    assert_eq!(job.status, JobStatus::Running);
    assert_eq!(job.total_count, 1);

    let items = db.job_items_for_job(&job_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, JobKind::RepositoryAnalysis);
    assert_eq!(items[0].target_id, repository_id.to_string());
    assert_eq!(items[0].status, JobStatus::Pending);
}

#[tokio::test]
async fn analyze_repository_helper_does_not_auto_requeue_failed_analysis_item() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_settings(SettingsInput {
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
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            102,
            "octo",
            "failed-repo",
        ))
        .await
        .unwrap();
    let job_id = format!("repository-analysis:{account_id}");
    db.upsert_job(JobInput {
        id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Repository analysis failed".to_string()),
        current_count: 0,
        total_count: 1,
        failed_count: 1,
        payload_json: serde_json::json!({"account_id": account_id}),
        result_json: None,
        error_message: Some("repository analysis timed out after 300 seconds".to_string()),
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{job_id}:repo:{repository_id}"),
        job_id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: repository_id.to_string(),
        target_label: Some("octo/failed-repo".to_string()),
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        payload_json: serde_json::json!({"repository_id": repository_id}),
        result_json: None,
        error_message: Some("repository analysis timed out after 300 seconds".to_string()),
    })
    .await
    .unwrap();

    let payload = analyze_repository_payload(&db, repository_id)
        .await
        .unwrap();

    assert_eq!(payload.message, "Repository analysis already queued.");
    let job = db.job_by_id(&job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(job.failed_count, 1);
    let items = db.job_items_for_job(&job_id).await.unwrap();
    assert_eq!(items[0].status, JobStatus::Failed);
    assert_eq!(items[0].stage, "analysis_failed");
}

#[tokio::test]
async fn settings_helper_ignores_blank_token_and_preserves_models() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("   ".to_string()),
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: None,
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("text-embedding-3-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload(&db).await.unwrap();

    assert!(!payload.github_configured);
    assert_eq!(payload.chat_provider.as_deref(), Some("openai-compatible"));
    assert!(!payload.chat_configured);
    assert_eq!(payload.chat_model.as_deref(), Some("gpt-4.1-mini"));
    assert_eq!(
        payload.embedding_provider.as_deref(),
        Some("openai-compatible")
    );
    assert!(!payload.embedding_configured);
    assert_eq!(
        payload.embedding_model.as_deref(),
        Some("text-embedding-3-small")
    );
    assert!(payload.local_credentials_notice.contains("stored locally"));
}

#[tokio::test]
async fn settings_helper_treats_ollama_chat_as_configured_without_api_key() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some("ollama".to_string()),
        chat_base_url: Some("http://localhost:11434".to_string()),
        chat_api_key: None,
        chat_model: Some("qwen3.6:27b".to_string()),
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

    let payload = load_settings_payload(&db).await.unwrap();

    assert_eq!(payload.chat_provider.as_deref(), Some("ollama"));
    assert!(payload.chat_configured);
    assert!(!payload.chat_api_key_set);
}

#[tokio::test]
async fn settings_payload_reports_github_authorization_state_from_both_persisted_tokens() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("alpha", "token-alpha").await.unwrap();

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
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
    })
    .await
    .unwrap();

    let payload = load_settings_payload(&db).await.unwrap();
    assert!(!payload.github_configured);
    assert_eq!(
        payload.github_authorization_state,
        GitHubAuthorizationState::Disconnected
    );

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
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

    let payload = load_settings_payload(&db).await.unwrap();
    assert!(payload.github_configured);
    assert_eq!(
        payload.github_authorization_state,
        GitHubAuthorizationState::Connected
    );

    db.secret_store()
        .delete_secret(&secret_key_for(None, "github_token"))
        .unwrap();
    let payload = load_settings_payload(&db).await.unwrap();
    assert!(!payload.github_configured);
    assert_eq!(
        payload.github_authorization_state,
        GitHubAuthorizationState::ReauthorizationRequired
    );

    db.secret_store()
        .set_secret(&secret_key_for(None, "github_token"), "token-alpha")
        .unwrap();
    db.secret_store()
        .delete_secret(&account_secret_key(account_id, SecretKind::GithubToken))
        .unwrap();
    let payload = load_settings_payload(&db).await.unwrap();
    assert!(!payload.github_configured);
    assert_eq!(
        payload.github_authorization_state,
        GitHubAuthorizationState::ReauthorizationRequired
    );
    assert_eq!(db.current_account().await.unwrap().unwrap().id, account_id);
    assert_eq!(
        db.get_settings().await.unwrap().unwrap().active_account_id,
        Some(account_id)
    );
}

#[tokio::test]
async fn settings_payload_requires_exactly_matching_github_session_tokens() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("alpha", "account-token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            901,
            "alpha",
            "preserved-repository",
        ))
        .await
        .unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("controller-token".to_string()),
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

    for controller_token in ["controller-token", " account-token "] {
        db.secret_store()
            .set_secret(&secret_key_for(None, "github_token"), controller_token)
            .unwrap();

        let payload = load_settings_payload(&db).await.unwrap();

        assert_eq!(
            payload.github_authorization_state,
            GitHubAuthorizationState::ReauthorizationRequired
        );
        assert!(!payload.github_configured);
        assert_eq!(db.current_account().await.unwrap().unwrap().id, account_id);
        assert_eq!(
            db.get_settings().await.unwrap().unwrap().active_account_id,
            Some(account_id)
        );
        assert_eq!(
            db.get_repository(repository_id)
                .await
                .unwrap()
                .unwrap()
                .full_name,
            "alpha/preserved-repository"
        );
    }
}

#[tokio::test]
async fn settings_payload_reads_controller_github_token_once() {
    let store = Arc::new(CountingControllerTokenReadStore::default());
    let db = Db::in_memory()
        .await
        .unwrap()
        .with_secret_store(store.clone());
    let account_id = db.upsert_account("alpha", "matching-token").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("matching-token".to_string()),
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
    store.reset_controller_token_reads();

    let payload = load_settings_payload(&db).await.unwrap();

    assert_eq!(
        payload.github_authorization_state,
        GitHubAuthorizationState::Connected
    );
    assert_eq!(store.controller_token_reads.load(Ordering::SeqCst), 1);
}

impl SecretStore for AccountTokenReadFailSecretStore {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
        self.inner.set_secret(key, value)
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        if self.fail_account_token_reads.load(Ordering::SeqCst)
            && key.starts_with("startools:account:")
            && key.ends_with(":github_token")
        {
            return Err(AppError::Storage(
                "injected account token read failure".to_string(),
            ));
        }
        self.inner.get_secret(key)
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        self.inner.delete_secret(key)
    }
}

#[tokio::test]
async fn settings_payload_propagates_account_token_read_errors() {
    let store = Arc::new(AccountTokenReadFailSecretStore::default());
    let db = Db::in_memory()
        .await
        .unwrap()
        .with_secret_store(store.clone());
    let account_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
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
    store.fail_account_token_reads.store(true, Ordering::SeqCst);

    let error = load_settings_payload(&db).await.unwrap_err();

    assert!(matches!(error, AppError::Storage(_)));
    assert!(!error.to_string().contains("token-alpha"));
}

#[tokio::test]
async fn settings_helper_clears_missing_active_account_reference() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: Some(999),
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

    let payload = load_settings_payload(&db).await.unwrap();

    assert!(!payload.github_configured);

    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(settings.github_token.as_deref(), Some("token-alpha"));
    assert_eq!(settings.active_account_id, None);
}

#[tokio::test]
async fn settings_helper_reports_chat_api_key_presence_without_local_reveal() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        chat_api_key: Some("sk-local-chat".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload(&db).await.unwrap();
    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["chat_api_key_set"], true);
    assert!(json.get("chat_api_key").is_none());
    assert!(!json.to_string().contains("sk-local-chat"));
}

#[tokio::test]
async fn settings_helper_marks_local_fastembed_as_configured_without_api_key() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("chat-key".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload(&db).await.unwrap();

    assert_eq!(
        payload.embedding_provider.as_deref(),
        Some("local-fastembed")
    );
    assert_eq!(
        payload.embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert!(payload.embedding_configured);
}

#[tokio::test]
async fn settings_helper_does_not_mark_unsupported_local_fastembed_model_as_configured() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("not-a-real-model".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload(&db).await.unwrap();

    assert_eq!(
        payload.embedding_provider.as_deref(),
        Some("local-fastembed")
    );
    assert_eq!(payload.embedding_model.as_deref(), Some("not-a-real-model"));
    assert!(!payload.embedding_configured);
}

#[tokio::test]
async fn settings_helper_includes_runtime_storage_usage_telemetry() {
    let sqlite_path = unique_temp_path("sqlite");
    let vector_path = unique_temp_path("vector");
    let nested_vector_path = vector_path.join("nested");
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("chat-key".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    fs::create_dir_all(&nested_vector_path).unwrap();
    fs::write(&sqlite_path, vec![1_u8; 11]).unwrap();
    fs::write(vector_path.join("root.bin"), vec![2_u8; 5]).unwrap();
    fs::write(nested_vector_path.join("segment.bin"), vec![3_u8; 7]).unwrap();

    let payload = load_settings_payload_with_storage_paths(
        &db,
        &sqlite_path.to_string_lossy(),
        &vector_path.to_string_lossy(),
    )
    .await
    .unwrap();
    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["chat_model"], "gpt-4.1-mini");
    assert_eq!(json["embedding_model"], "intfloat/multilingual-e5-small");
    assert_eq!(json["storage_usage"]["sqlite_bytes"], 11);
    assert_eq!(json["storage_usage"]["vector_bytes"], 12);
    assert_eq!(json["storage_usage"]["total_bytes"], 23);
    assert!(json["storage_usage"]["calculated_at"]
        .as_i64()
        .is_some_and(|value| value > 0));

    fs::remove_file(sqlite_path).unwrap();
    fs::remove_dir_all(vector_path).unwrap();
}

#[tokio::test]
async fn settings_helper_marks_local_embedding_ready_when_model_cache_exists() {
    let app_data_dir = unique_temp_path("local-ready-app-data");
    let local_embedding_data_dir = app_data_dir.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
    let blobs_dir = local_embedding_cache_dir_from_data_dir(&local_embedding_data_dir)
        .join("models--intfloat--multilingual-e5-small")
        .join("blobs");
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("chat-key".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    fs::create_dir_all(&blobs_dir).unwrap();
    fs::create_dir_all(
        blobs_dir
            .parent()
            .unwrap()
            .join("snapshots")
            .join("revision-1"),
    )
    .unwrap();
    fs::write(
        blobs_dir
            .parent()
            .unwrap()
            .join("snapshots")
            .join("revision-1")
            .join("model.onnx"),
        vec![3_u8; 7],
    )
    .unwrap();
    fs::write(&account_paths.sqlite_path, vec![1_u8; 11]).unwrap();
    fs::write(blobs_dir.join("part-1"), vec![2_u8; 7]).unwrap();

    let payload = load_settings_payload_with_storage_paths_and_local_embedding_data_dir(
        &db,
        &account_paths.sqlite_path.to_string_lossy(),
        &account_paths.vector_path.to_string_lossy(),
        &local_embedding_data_dir,
    )
    .await
    .unwrap();

    assert!(payload.embedding_configured);
    assert!(payload.local_embedding_ready);

    remove_dir_all_with_retries(app_data_dir).unwrap();
}

#[tokio::test]
async fn settings_helper_marks_removed_runtime_model_as_not_ready() {
    let app_data_dir = unique_temp_path("local-not-ready-app-data");
    let local_embedding_data_dir = app_data_dir.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#,
    );
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
    let blobs_dir = local_embedding_cache_dir_from_data_dir(&local_embedding_data_dir)
        .join("models--intfloat--multilingual-e5-small")
        .join("blobs");
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("chat-key".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    fs::create_dir_all(&blobs_dir).unwrap();
    fs::write(&account_paths.sqlite_path, vec![1_u8; 11]).unwrap();
    fs::write(blobs_dir.join("part-1"), vec![2_u8; 7]).unwrap();

    let payload = load_settings_payload_with_storage_paths_and_local_embedding_data_dir(
        &db,
        &account_paths.sqlite_path.to_string_lossy(),
        &account_paths.vector_path.to_string_lossy(),
        &local_embedding_data_dir,
    )
    .await
    .unwrap();

    assert!(payload.embedding_configured);
    assert!(!payload.local_embedding_ready);

    remove_dir_all_with_retries(app_data_dir).unwrap();
}

#[tokio::test]
async fn settings_payload_reports_active_search_ready_while_desired_index_builds() {
    let root = unique_temp_path("settings-active-ready-desired-running");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Small","recommended":true},{"id":"intfloat/multilingual-e5-base","label":"Base","recommended":false}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-small");
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-base");

    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-local-fastembed-intfloat-multilingual-e5-small".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-small".to_string(),
        embedding_dim: Some(384),
        status: EmbeddingIndexJobStatus::Completed,
        total_count: 10,
        completed_count: 10,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 10,
        completed_count: 4,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload_with_storage_paths_and_local_embedding_data_dir(
        &db,
        root.join("app.sqlite").to_string_lossy().as_ref(),
        root.join("vectors").to_string_lossy().as_ref(),
        &local_embedding_data_dir,
    )
    .await
    .unwrap();

    assert_eq!(payload.vector_index.status, "running");
    assert_eq!(
        payload.embedding_search.desired_index.indexed_repositories,
        4
    );
    assert_eq!(payload.embedding_search.active_index.status, "completed");
    assert!(payload.embedding_search.active_search_available);
    assert_eq!(
        payload.embedding_search.search_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert!(payload.embedding_search.pending_promotion);

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn settings_payload_requires_remote_embedding_key_for_active_search() {
    let root = unique_temp_path("settings-remote-active-missing-key");
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: None,
        embedding_model: Some("text-embedding-3-small".to_string()),
        active_embedding_provider: Some("openai-compatible".to_string()),
        active_embedding_model: Some("text-embedding-3-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-openai-compatible-text-embedding-3-small".to_string(),
        embedding_provider: "openai-compatible".to_string(),
        embedding_model: "text-embedding-3-small".to_string(),
        embedding_dim: Some(1536),
        status: EmbeddingIndexJobStatus::Completed,
        total_count: 10,
        completed_count: 10,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload_with_storage_paths(
        &db,
        root.join("app.sqlite").to_string_lossy().as_ref(),
        root.join("vectors").to_string_lossy().as_ref(),
    )
    .await
    .unwrap();

    assert!(!payload.embedding_configured);
    assert_eq!(payload.embedding_search.active_index.status, "completed");
    assert!(!payload.embedding_search.active_search_available);
    assert_eq!(payload.embedding_search.search_provider, None);
    assert_eq!(payload.embedding_search.search_model, None);
    assert_eq!(
        payload
            .embedding_search
            .search_unavailable_reason
            .as_deref(),
        Some("active_index_unavailable")
    );

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn settings_payload_rejects_unsupported_active_embedding_provider_for_search() {
    let root = unique_temp_path("settings-unsupported-active-provider");
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("unsupported-provider".to_string()),
        embedding_base_url: None,
        embedding_api_key: Some("embedding-key".to_string()),
        embedding_model: Some("custom-embedding-model".to_string()),
        active_embedding_provider: Some("unsupported-provider".to_string()),
        active_embedding_model: Some("custom-embedding-model".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-unsupported-provider-custom-embedding-model".to_string(),
        embedding_provider: "unsupported-provider".to_string(),
        embedding_model: "custom-embedding-model".to_string(),
        embedding_dim: Some(1536),
        status: EmbeddingIndexJobStatus::Completed,
        total_count: 10,
        completed_count: 10,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload_with_storage_paths(
        &db,
        root.join("app.sqlite").to_string_lossy().as_ref(),
        root.join("vectors").to_string_lossy().as_ref(),
    )
    .await
    .unwrap();

    assert!(!payload.embedding_configured);
    assert_eq!(payload.embedding_search.active_index.status, "completed");
    assert!(!payload.embedding_search.active_search_available);
    assert_eq!(payload.embedding_search.search_provider, None);
    assert_eq!(payload.embedding_search.search_model, None);
    assert_eq!(
        payload
            .embedding_search
            .search_unavailable_reason
            .as_deref(),
        Some("active_index_unavailable")
    );

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn save_settings_rejects_uninstalled_local_embedding_model() {
    let root = unique_temp_path("save-local-uninstalled");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let sqlite_path = root.join("app.sqlite");
    let vector_path = root.join("vectors");
    let db = Db::in_memory().await.unwrap();

    let error = save_settings_payload_with_storage_paths_and_local_embedding_data_dir(
        &db,
        &sqlite_path.to_string_lossy(),
        &vector_path.to_string_lossy(),
        &local_embedding_data_dir,
        SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: None,
            chat_api_key: Some("chat-key".to_string()),
            chat_model: Some("gpt-4.1-mini".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        },
    )
    .await
    .unwrap_err();

    assert!(error
        .to_string()
        .contains("must be installed before it can be selected"));

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn save_settings_accepts_installed_local_embedding_model() {
    let root = unique_temp_path("save-local-installed");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let sqlite_path = root.join("app.sqlite");
    let vector_path = root.join("vectors");
    let blobs_dir = local_embedding_cache_dir_from_data_dir(&local_embedding_data_dir)
        .join("models--intfloat--multilingual-e5-small")
        .join("blobs");
    fs::create_dir_all(&blobs_dir).unwrap();
    fs::create_dir_all(
        blobs_dir
            .parent()
            .unwrap()
            .join("snapshots")
            .join("revision-1"),
    )
    .unwrap();
    fs::write(
        blobs_dir
            .parent()
            .unwrap()
            .join("snapshots")
            .join("revision-1")
            .join("model.onnx"),
        vec![3_u8; 7],
    )
    .unwrap();
    fs::write(blobs_dir.join("part-1"), vec![2_u8; 7]).unwrap();
    let db = Db::in_memory().await.unwrap();

    let payload = save_settings_payload_with_storage_paths_and_local_embedding_data_dir(
        &db,
        &sqlite_path.to_string_lossy(),
        &vector_path.to_string_lossy(),
        &local_embedding_data_dir,
        SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: None,
            chat_api_key: Some("chat-key".to_string()),
            chat_model: Some("gpt-4.1-mini".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(
        payload.embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert!(payload.local_embedding_ready);

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn saving_different_local_embedding_model_starts_embedding_index_job() {
    let root = unique_temp_path("save-local-rebuild");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true},{"id":"intfloat/multilingual-e5-base","label":"Multilingual E5 Base","recommended":false}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-small");
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-base");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: None,
            chat_api_key: Some("chat-key".to_string()),
            chat_model: Some("gpt-4.1-mini".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let controller_account_id = 1;
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    for github_id in [101, 102] {
        let repository_id = account_db
            .upsert_repository(sample_repository_input(
                account_id, github_id, "octo", "repo",
            ))
            .await
            .unwrap();
        account_db
            .upsert_repo_analysis(repository_id, &sample_output("Indexed repository", 90))
            .await
            .unwrap();
    }

    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db.clone(),
            controller_account_id,
            account_db.clone(),
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir.clone());

    let payload = save_settings_payload_for_state(
        &state,
        SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.vector_index.status, "running");
    assert_eq!(
        payload.vector_index.embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );
    assert_eq!(payload.vector_index.indexed_repositories, 0);
    assert_eq!(payload.vector_index.total_repositories, 2);
    assert_eq!(payload.active_embedding_model, None);

    let job = account_db
        .embedding_index_job("embedding-index-local-fastembed-intfloat-multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, EmbeddingIndexJobStatus::Running);
    assert_eq!(job.total_count, 2);
    assert_eq!(job.completed_count, 0);

    assert_eq!(pending_embedding_job_item_count(&account_db).await, 2);
    let unified_job = account_db
        .job_by_id("embedding-index:1:local-fastembed:intfloat__multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(unified_job.status, JobStatus::Running);
    assert_eq!(unified_job.total_count, 2);
    let unified_items = account_db
        .job_items_for_job("embedding-index:1:local-fastembed:intfloat__multilingual-e5-base")
        .await
        .unwrap();
    assert_eq!(unified_items.len(), 2);

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn saving_embedding_model_with_completed_index_promotes_active_without_rebuild() {
    let root = unique_temp_path("save-completed-index-promotes");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true},{"id":"intfloat/multilingual-e5-base","label":"Multilingual E5 Base","recommended":false}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-small");
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-base");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: None,
            chat_api_key: Some("chat-key".to_string()),
            chat_model: Some("gpt-4.1-mini".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    for github_id in [301, 302] {
        let repository_id = account_db
            .upsert_repository(sample_repository_input(
                account_id, github_id, "octo", "repo",
            ))
            .await
            .unwrap();
        account_db
            .upsert_repo_analysis(repository_id, &sample_output("Indexed repository", 90))
            .await
            .unwrap();
        account_db
            .upsert_repo_embedding_status(RepoEmbeddingStatusInput {
                repo_id: repository_id,
                embedding_provider: "local-fastembed".to_string(),
                embedding_model: "intfloat/multilingual-e5-base".to_string(),
                embedding_dim: Some(768),
                embedding_text_hash: format!("hash-{github_id}"),
                status: RepoEmbeddingStatusKind::Embedded,
                error_message: None,
            })
            .await
            .unwrap();
    }
    account_db
        .upsert_vector_index_state(VectorIndexStateInput {
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            status: VectorIndexStatus::Ready,
            total_repositories: 2,
            indexed_repositories: 2,
            last_error: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: None,
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 2,
            completed_count: 2,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db.clone(),
            1,
            account_db.clone(),
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir.clone());

    let payload = save_settings_payload_for_state(
        &state,
        SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(
        payload.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );
    assert_eq!(pending_embedding_job_item_count(&account_db).await, 0);

    let settings = controller_db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn saving_embedding_model_with_missing_index_keeps_old_active_and_starts_job() {
    let root = unique_temp_path("save-missing-index-starts");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true},{"id":"intfloat/multilingual-e5-base","label":"Multilingual E5 Base","recommended":false}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-small");
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-base");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: None,
            chat_api_key: Some("chat-key".to_string()),
            chat_model: Some("gpt-4.1-mini".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    for github_id in [101, 102] {
        let repository_id = account_db
            .upsert_repository(sample_repository_input(
                account_id, github_id, "octo", "repo",
            ))
            .await
            .unwrap();
        account_db
            .upsert_repo_analysis(repository_id, &sample_output("Indexed repository", 90))
            .await
            .unwrap();
    }
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db.clone(),
            1,
            account_db.clone(),
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir.clone());

    let payload = save_settings_payload_for_state(
        &state,
        SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(
        payload.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert_eq!(payload.vector_index.status, "running");
    assert_eq!(payload.vector_index.indexed_repositories, 0);
    assert_eq!(payload.vector_index.total_repositories, 2);
    let job = account_db
        .embedding_index_job("embedding-index-local-fastembed-intfloat-multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, EmbeddingIndexJobStatus::Running);
    assert_eq!(job.total_count, 2);
    assert_eq!(pending_embedding_job_item_count(&account_db).await, 2);
    let unified_items = account_db
        .job_items_for_job("embedding-index:1:local-fastembed:intfloat__multilingual-e5-base")
        .await
        .unwrap();
    assert_eq!(unified_items.len(), 2);

    let settings = controller_db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn saving_embedding_model_starts_job_while_legacy_vector_rebuild_is_running() {
    let root = unique_temp_path("save-local-rebuild-locked");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true},{"id":"intfloat/multilingual-e5-base","label":"Multilingual E5 Base","recommended":false}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-base");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let controller_account_id = 1;
    let account_db = Db::in_memory().await.unwrap();
    account_db
        .upsert_vector_index_state(VectorIndexStateInput {
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-small".to_string(),
            status: VectorIndexStatus::Rebuilding,
            total_repositories: 2,
            indexed_repositories: 1,
            last_error: None,
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db.clone(),
            controller_account_id,
            account_db,
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir.clone());

    let payload = save_settings_payload_for_state(
        &state,
        SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(
        payload.embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );
    assert_eq!(payload.vector_index.status, "completed");
    assert_eq!(payload.vector_index.indexed_repositories, 0);
    assert_eq!(payload.vector_index.total_repositories, 0);
    let job = state
        .mounted_account()
        .unwrap()
        .db
        .embedding_index_job("embedding-index-local-fastembed-intfloat-multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.status, EmbeddingIndexJobStatus::Completed);

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn ai_finder_rejects_when_no_active_embedding_index_is_ready() {
    let root = unique_temp_path("ai-finder-no-active-index");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-base","label":"Multilingual E5 Base","recommended":true}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-base");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db,
            1,
            account_db,
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir);

    let error = run_ai_finder_command_payload_for_state(
        &state,
        AiFinderInput {
            query: "react dashboard".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
    )
    .await
    .unwrap_err();

    assert!(error.to_string().contains("no_active_embedding_model"));

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn ai_finder_uses_active_ready_index_while_desired_index_is_rebuilding() {
    let root = unique_temp_path("ai-finder-active-ready-desired-rebuilding");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: Some("embedding-key".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_embedding_provider: Some("openai-compatible".to_string()),
            active_embedding_model: Some("text-embedding-3-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_db = Db::in_memory().await.unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-openai-compatible-text-embedding-3-small".to_string(),
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 0,
            completed_count: 0,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            status: EmbeddingIndexJobStatus::Running,
            total_count: 10,
            completed_count: 4,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db,
            1,
            account_db,
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    );

    let payload = run_ai_finder_command_payload_for_state(
        &state,
        AiFinderInput {
            query: "react dashboard".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "semantic");
    assert!(payload.candidates.is_empty());

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn ai_finder_command_searches_mounted_account_without_account_db_current_account() {
    let root = unique_temp_path("ai-finder-mounted-account-no-account-settings");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: Some(124),
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_base_url: None,
            embedding_api_key: Some("embedding-key".to_string()),
            embedding_model: Some("text-embedding-3-small".to_string()),
            active_embedding_provider: Some("openai-compatible".to_string()),
            active_embedding_model: Some("text-embedding-3-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let mounted_account_id = 124;
    let repository_id = account_db
        .upsert_repository(sample_repository_input(
            mounted_account_id,
            402,
            "mounted",
            "react-admin",
        ))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(
            repository_id,
            &sample_output("React dashboard components", 90),
        )
        .await
        .unwrap();
    account_db
        .upsert_repo_embedding_status(RepoEmbeddingStatusInput {
            repo_id: repository_id,
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            embedding_text_hash: "hash-402".to_string(),
            status: RepoEmbeddingStatusKind::Embedded,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_vector_index_state(VectorIndexStateInput {
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            status: VectorIndexStatus::Ready,
            total_repositories: 1,
            indexed_repositories: 1,
            last_error: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-openai-compatible-text-embedding-3-small".to_string(),
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 1,
            completed_count: 1,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db,
            mounted_account_id,
            account_db,
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    );

    let payload = run_ai_finder_command_payload_for_state(
        &state,
        AiFinderInput {
            query: "react dashboard".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "semantic");
    assert_eq!(payload.candidates.len(), 1);
    assert_eq!(payload.candidates[0].full_name, "mounted/react-admin");

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn semantic_search_command_uses_ai_finder_results_for_current_account() {
    let root = unique_temp_path("semantic-search-ai-finder-results");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: Some(124),
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_base_url: None,
            embedding_api_key: Some("embedding-key".to_string()),
            embedding_model: Some("text-embedding-3-small".to_string()),
            active_embedding_provider: Some("openai-compatible".to_string()),
            active_embedding_model: Some("text-embedding-3-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let mounted_account_id = 124;
    let repository_id = account_db
        .upsert_repository(sample_repository_input(
            mounted_account_id,
            405,
            "mounted",
            "searchable",
        ))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(
            repository_id,
            &sample_output("React dashboard search result", 90),
        )
        .await
        .unwrap();
    account_db
        .upsert_repo_embedding_status(RepoEmbeddingStatusInput {
            repo_id: repository_id,
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            embedding_text_hash: "hash-405".to_string(),
            status: RepoEmbeddingStatusKind::Embedded,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_vector_index_state(VectorIndexStateInput {
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            status: VectorIndexStatus::Ready,
            total_repositories: 1,
            indexed_repositories: 1,
            last_error: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-openai-compatible-text-embedding-3-small".to_string(),
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 1,
            completed_count: 1,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db,
            mounted_account_id,
            account_db,
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    );

    let results = semantic_search_payloads_for_state(&state, "react dashboard")
        .await
        .unwrap();

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].entity_type, "repository");
    assert_eq!(results[0].entity_id, repository_id);
    assert_eq!(results[0].title, "mounted/searchable");

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn ai_finder_rejects_completed_active_job_when_vector_index_is_not_ready() {
    let root = unique_temp_path("ai-finder-completed-active-job-missing-index");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_base_url: None,
            embedding_api_key: Some("embedding-key".to_string()),
            embedding_model: Some("text-embedding-3-small".to_string()),
            active_embedding_provider: Some("openai-compatible".to_string()),
            active_embedding_model: Some("text-embedding-3-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    account_db
        .upsert_repository(sample_repository_input(account_id, 401, "octo", "repo"))
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-openai-compatible-text-embedding-3-small".to_string(),
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 1,
            completed_count: 1,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db,
            1,
            account_db,
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    );

    let error = run_ai_finder_command_payload_for_state(
        &state,
        AiFinderInput {
            query: "react dashboard".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
    )
    .await
    .unwrap_err();

    assert!(error.to_string().contains("active_index_missing"));

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn settings_payload_allows_search_while_active_vector_index_is_still_building() {
    let root = unique_temp_path("settings-partial-active-index-search");

    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    account_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
            active_account_id: Some(account_id),
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_base_url: None,
            embedding_api_key: Some("embedding-key".to_string()),
            embedding_model: Some("text-embedding-3-small".to_string()),
            active_embedding_provider: Some("openai-compatible".to_string()),
            active_embedding_model: Some("text-embedding-3-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let embedded_repo = account_db
        .upsert_repository(sample_repository_input(account_id, 503, "octo", "embedded"))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(embedded_repo, &sample_output("Indexed repository", 90))
        .await
        .unwrap();
    let pending_repo = account_db
        .upsert_repository(sample_repository_input(account_id, 504, "octo", "pending"))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(pending_repo, &sample_output("Waiting for vector index", 88))
        .await
        .unwrap();
    account_db
        .upsert_repo_embedding_status(RepoEmbeddingStatusInput {
            repo_id: embedded_repo,
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            embedding_text_hash: "hash-503".to_string(),
            status: RepoEmbeddingStatusKind::Embedded,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_vector_index_state(VectorIndexStateInput {
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            status: VectorIndexStatus::Rebuilding,
            total_repositories: 2,
            indexed_repositories: 1,
            last_error: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-openai-compatible-text-embedding-3-small".to_string(),
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            status: EmbeddingIndexJobStatus::Running,
            total_count: 2,
            completed_count: 1,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();

    let payload = load_settings_payload_with_storage_paths(
        &account_db,
        root.join("app.sqlite").to_string_lossy().as_ref(),
        root.join("vectors").to_string_lossy().as_ref(),
    )
    .await
    .unwrap();

    assert!(payload.embedding_search.active_search_available);
    assert_eq!(
        payload.embedding_search.search_model.as_deref(),
        Some("text-embedding-3-small")
    );
    assert_eq!(payload.embedding_search.search_unavailable_reason, None);

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn settings_payload_recovers_ready_vector_index_for_completed_embedded_legacy_job() {
    let root = unique_temp_path("settings-recovers-missing-vector-index");

    let account_db = Db::in_memory().await.unwrap();
    account_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_base_url: None,
            embedding_api_key: Some("embedding-key".to_string()),
            embedding_model: Some("text-embedding-3-small".to_string()),
            active_embedding_provider: Some("openai-compatible".to_string()),
            active_embedding_model: Some("text-embedding-3-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    let repository_id = account_db
        .upsert_repository(sample_repository_input(account_id, 402, "octo", "repo"))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(repository_id, &sample_output("Indexed repository", 90))
        .await
        .unwrap();
    account_db
        .upsert_repo_embedding_status(RepoEmbeddingStatusInput {
            repo_id: repository_id,
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            embedding_text_hash: "hash-402".to_string(),
            status: RepoEmbeddingStatusKind::Embedded,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-openai-compatible-text-embedding-3-small".to_string(),
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 1,
            completed_count: 1,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();

    let payload = load_settings_payload_with_storage_paths(
        &account_db,
        root.join("app.sqlite").to_string_lossy().as_ref(),
        root.join("vectors").to_string_lossy().as_ref(),
    )
    .await
    .unwrap();

    assert!(payload.embedding_search.active_search_available);
    assert_eq!(payload.embedding_search.active_index.status, "completed");
    let vector_index = account_db
        .vector_index_state("openai-compatible", "text-embedding-3-small")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(vector_index.status, VectorIndexStatus::Ready);
    assert_eq!(vector_index.total_repositories, 1);
    assert_eq!(vector_index.indexed_repositories, 1);

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn settings_payload_reports_embedding_dependency_counts_when_completed_job_counts_are_stale()
{
    let root = unique_temp_path("settings-stale-completed-embedding-counts");

    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    account_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
            active_account_id: Some(account_id),
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_base_url: None,
            embedding_api_key: Some("embedding-key".to_string()),
            embedding_model: Some("text-embedding-3-small".to_string()),
            active_embedding_provider: Some("openai-compatible".to_string()),
            active_embedding_model: Some("text-embedding-3-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let embedded_repo = account_db
        .upsert_repository(sample_repository_input(account_id, 501, "octo", "embedded"))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(embedded_repo, &sample_output("Indexed repository", 90))
        .await
        .unwrap();
    account_db
        .upsert_repository(sample_repository_input(account_id, 502, "octo", "waiting"))
        .await
        .unwrap();
    account_db
        .upsert_repo_embedding_status(RepoEmbeddingStatusInput {
            repo_id: embedded_repo,
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            embedding_text_hash: "hash-501".to_string(),
            status: RepoEmbeddingStatusKind::Embedded,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_vector_index_state(VectorIndexStateInput {
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            status: VectorIndexStatus::Ready,
            total_repositories: 0,
            indexed_repositories: 0,
            last_error: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-openai-compatible-text-embedding-3-small".to_string(),
            embedding_provider: "openai-compatible".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            embedding_dim: Some(1536),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 0,
            completed_count: 0,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();

    let payload = load_settings_payload_with_storage_paths(
        &account_db,
        root.join("app.sqlite").to_string_lossy().as_ref(),
        root.join("vectors").to_string_lossy().as_ref(),
    )
    .await
    .unwrap();

    assert!(payload.embedding_search.active_search_available);
    assert_eq!(payload.embedding_search.active_index.total_repositories, 2);
    assert_eq!(
        payload.embedding_search.active_index.indexed_repositories,
        1
    );
    assert_eq!(payload.vector_index.total_repositories, 2);
    assert_eq!(payload.vector_index.indexed_repositories, 1);

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn settings_helper_preserves_sqlite_storage_usage_when_vector_usage_fails() {
    let sqlite_path = unique_temp_path("sqlite");
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("chat-key".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    fs::write(&sqlite_path, vec![1_u8; 11]).unwrap();

    let payload = load_settings_payload_with_storage_paths(
        &db,
        &sqlite_path.to_string_lossy(),
        "invalid\0vector-path",
    )
    .await
    .unwrap();
    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["chat_model"], "gpt-4.1-mini");
    assert_eq!(json["embedding_model"], "intfloat/multilingual-e5-small");
    assert_eq!(json["storage_usage"]["sqlite_bytes"], 11);
    assert_eq!(json["storage_usage"]["vector_bytes"], 0);
    assert_eq!(json["storage_usage"]["total_bytes"], 11);
    assert!(json["storage_usage"]["calculated_at"]
        .as_i64()
        .is_some_and(|value| value > 0));

    fs::remove_file(sqlite_path).unwrap();
}

#[tokio::test]
async fn upsert_account_uses_github_user_id_as_stable_identity_key() {
    let db = Db::controller_in_memory().await.unwrap();

    let first_account_id = db
        .upsert_account_identity(42, "octo", "token-alpha")
        .await
        .unwrap();
    let second_account_id = db
        .upsert_account_identity(42, "octo-renamed", "token-beta")
        .await
        .unwrap();

    assert_eq!(first_account_id, second_account_id);

    let account = db.account_by_github_user_id(42).await.unwrap().unwrap();
    assert_eq!(account.id, first_account_id);
    assert_eq!(account.github_login, "octo-renamed");
    assert_eq!(account.github_user_id, 42);
    assert_eq!(
        db.github_token_for_account(first_account_id)
            .await
            .unwrap()
            .as_deref(),
        Some("token-beta")
    );

    let account_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(account_count, 1);
}

#[tokio::test]
async fn controller_settings_and_accounts_live_in_global_controller_store() {
    let controller_db_path = unique_temp_path("controller-db.sqlite");
    let runtime_db_path = unique_temp_path("runtime-db.sqlite");

    let controller_db = Db::connect_controller(&controller_db_path).await.unwrap();
    let runtime_db = Db::connect(&runtime_db_path).await.unwrap();

    let account_id = controller_db
        .upsert_account_identity(7, "controller-user", "controller-token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: Some("Iv1.controller".to_string()),
            github_client_secret: Some("controller-secret".to_string()),
            github_token: Some("controller-token".to_string()),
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

    let controller_settings = controller_db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        controller_settings.github_client_id.as_deref(),
        Some("Iv1.controller")
    );
    assert_eq!(
        controller_settings.github_token.as_deref(),
        Some("controller-token")
    );
    assert_eq!(controller_settings.active_account_id, Some(account_id));

    let controller_account = controller_db
        .account_by_github_user_id(7)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(controller_account.github_login, "controller-user");
    let current_account = controller_db.current_account().await.unwrap().unwrap();
    assert_eq!(current_account.id, account_id);
    assert_eq!(current_account.github_user_id, 7);
    assert_eq!(current_account.github_login, "controller-user");

    let storage_key: String =
        sqlx::query_scalar("SELECT storage_key FROM accounts WHERE github_user_id = 7")
            .fetch_one(controller_db.pool())
            .await
            .unwrap();
    assert_eq!(storage_key, "7");

    let controller_metadata_exists: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'controller_metadata'",
    )
    .fetch_one(controller_db.pool())
    .await
    .unwrap();
    assert_eq!(controller_metadata_exists, 1);

    let runtime_settings = runtime_db.get_settings().await.unwrap();
    assert_eq!(runtime_settings, None);

    let runtime_account_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts")
        .fetch_one(runtime_db.pool())
        .await
        .unwrap();
    assert_eq!(runtime_account_count, 0);

    drop(runtime_db);
    drop(controller_db);
    remove_sqlite_file_set(&runtime_db_path);
    remove_sqlite_file_set(&controller_db_path);
}

#[test]
fn active_account_mounts_account_specific_sqlite_and_vector_paths() {
    let app_data_dir = unique_temp_path("account-paths");
    let expected_sqlite = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("app.sqlite");
    let expected_vectors = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("vectors");

    let resolved = resolve_account_storage_paths(&app_data_dir, "1000001");

    assert_eq!(resolved.sqlite_path, expected_sqlite);
    assert_eq!(resolved.vector_path, expected_vectors);
}

#[tokio::test]
async fn sign_out_clears_session_and_keeps_account_storage() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let app_data_dir = unique_temp_path("sign-out-keeps-storage");
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: Some("Iv1.local".to_string()),
            github_client_secret: Some("ghs_local".to_string()),
            github_token: Some("token".to_string()),
            active_account_id: Some(account_id),
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: Some("https://api.example.test/v1".to_string()),
            chat_api_key: Some("sk-test".to_string()),
            chat_model: Some("gpt-test".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: Some("https://api.example.test/v1".to_string()),
            embedding_api_key: Some("emb-test".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            input_price_per_million: Some(0.15),
            output_price_per_million: Some(0.6),
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite",
        MountedAccountState::new(
            controller_db.clone(),
            account_id,
            Db::connect(&account_paths.sqlite_path).await.unwrap(),
            account_paths.sqlite_path.to_string_lossy().into_owned(),
            account_paths.vector_path.to_string_lossy().into_owned(),
        ),
    );

    let payload = startools_lib::commands::sign_out_current_account_payload(&state)
        .await
        .unwrap();
    let settings = controller_db.get_settings().await.unwrap().unwrap();

    assert!(!payload.github_configured);
    assert_eq!(settings.github_token, None);
    assert_eq!(settings.active_account_id, None);
    assert!(state.mounted_account().is_none());
    assert!(account_paths.sqlite_path.exists());
    assert!(account_paths.vector_path.exists());

    let _ = fs::remove_file(account_paths.sqlite_path);
    let _ = fs::remove_dir_all(account_paths.vector_path.parent().unwrap());
}

#[tokio::test]
async fn purge_rejects_when_sync_is_running() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: Some("Iv1.local".to_string()),
            github_client_secret: Some("ghs_local".to_string()),
            github_token: Some("token".to_string()),
            active_account_id: Some(account_id),
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: Some("https://api.example.test/v1".to_string()),
            chat_api_key: Some("sk-test".to_string()),
            chat_model: Some("gpt-test".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: Some("https://api.example.test/v1".to_string()),
            embedding_api_key: Some("emb-test".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            input_price_per_million: Some(0.15),
            output_price_per_million: Some(0.6),
        })
        .await
        .unwrap();
    account_db
        .create_sync_run(NewSyncRun {
            account_id,
            trigger_source: SyncTriggerSource::Manual,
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
            "app.sqlite",
            "vectors",
        ),
    );

    let error = startools_lib::commands::purge_current_account_and_sign_out_payload(&state)
        .await
        .unwrap_err();

    assert!(error.to_string().contains("running"));
}

#[tokio::test]
async fn purge_rejects_when_repository_jobs_are_running() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: Some("Iv1.local".to_string()),
            github_client_secret: Some("ghs_local".to_string()),
            github_token: Some("token".to_string()),
            active_account_id: Some(account_id),
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: Some("https://api.example.test/v1".to_string()),
            chat_api_key: Some("sk-test".to_string()),
            chat_model: Some("gpt-test".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: Some("https://api.example.test/v1".to_string()),
            embedding_api_key: Some("emb-test".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            input_price_per_million: Some(0.15),
            output_price_per_million: Some(0.6),
        })
        .await
        .unwrap();
    let repository_id = account_db
        .upsert_repository(sample_repository_input(
            account_id,
            801,
            "octo",
            "running-job",
        ))
        .await
        .unwrap();
    account_db
        .upsert_job(JobInput {
            id: "repository-analysis:purge".to_string(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Running,
            stage: "analysis_running_llm".to_string(),
            title: "Repository analysis".to_string(),
            message: Some("Analyzing repository".to_string()),
            current_count: 0,
            total_count: 1,
            failed_count: 0,
            payload_json: serde_json::json!({ "account_id": account_id }),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_job_item(JobItemInput {
            id: format!("repository-analysis:purge:repo:{repository_id}"),
            job_id: "repository-analysis:purge".to_string(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            target_type: "repository".to_string(),
            target_id: repository_id.to_string(),
            target_label: Some("octo/running-job".to_string()),
            status: JobStatus::Running,
            stage: "analysis_running_llm".to_string(),
            payload_json: serde_json::json!({ "repository_id": repository_id }),
            result_json: None,
            error_message: None,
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
            "app.sqlite",
            "vectors",
        ),
    );

    let error = startools_lib::commands::purge_current_account_and_sign_out_payload(&state)
        .await
        .unwrap_err();

    assert!(error.to_string().contains("running"));
}

#[tokio::test]
async fn purge_deletes_active_account_storage_and_controller_row() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let app_data_dir = unique_temp_path("purge-account");
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
    let account_root = account_paths.vector_path.parent().unwrap().to_path_buf();
    fs::write(account_root.join("marker.txt"), b"purge-me").unwrap();
    fs::write(account_paths.vector_path.join("segment.bin"), b"vector").unwrap();
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: Some("Iv1.local".to_string()),
            github_client_secret: Some("ghs_local".to_string()),
            github_token: Some("token".to_string()),
            active_account_id: Some(account_id),
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: Some("https://api.example.test/v1".to_string()),
            chat_api_key: Some("sk-test".to_string()),
            chat_model: Some("gpt-test".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: Some("https://api.example.test/v1".to_string()),
            embedding_api_key: Some("emb-test".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            input_price_per_million: Some(0.15),
            output_price_per_million: Some(0.6),
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite",
        MountedAccountState::new(
            controller_db.clone(),
            account_id,
            Db::connect(&account_paths.sqlite_path).await.unwrap(),
            account_paths.sqlite_path.to_string_lossy().into_owned(),
            account_paths.vector_path.to_string_lossy().into_owned(),
        ),
    );

    let payload = startools_lib::commands::purge_current_account_and_sign_out_payload(&state)
        .await
        .unwrap();
    let settings = controller_db.get_settings().await.unwrap().unwrap();

    assert!(!payload.github_configured);
    assert!(state.mounted_account().is_none());
    assert!(!account_root.exists());
    assert!(!account_paths.sqlite_path.exists());
    assert!(!account_paths.vector_path.exists());
    assert!(controller_db
        .account_by_github_user_id(1000001)
        .await
        .unwrap()
        .is_none());
    assert_eq!(settings.github_token, None);
    assert_eq!(settings.active_account_id, None);
    assert_eq!(settings.github_client_id.as_deref(), Some("Iv1.local"));
    assert_eq!(settings.github_client_secret, None);
    assert_eq!(settings.chat_provider, None);
    assert_eq!(settings.chat_base_url, None);
    assert_eq!(settings.chat_api_key, None);
    assert_eq!(settings.chat_model, None);
    assert_eq!(settings.embedding_provider, None);
    assert_eq!(settings.embedding_base_url, None);
    assert_eq!(settings.embedding_api_key, None);
    assert_eq!(settings.embedding_model, None);
    assert_eq!(settings.active_embedding_provider, None);
    assert_eq!(settings.active_embedding_model, None);
    assert_eq!(settings.input_price_per_million, None);
    assert_eq!(settings.output_price_per_million, None);
    assert!(!payload.chat_configured);
    assert!(!payload.embedding_configured);
}

#[tokio::test]
async fn purge_restores_account_storage_when_controller_cleanup_fails() {
    let secret_store = Arc::new(DeleteFailSecretStore::default());
    let controller_db = Db::controller_in_memory()
        .await
        .unwrap()
        .with_secret_store(secret_store.clone());
    let app_data_dir = unique_temp_path("purge-rollback");
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
    let account_root = account_paths.vector_path.parent().unwrap().to_path_buf();
    fs::write(account_root.join("marker.txt"), b"keep-me").unwrap();
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: Some("Iv1.local".to_string()),
            github_client_secret: Some("client-secret".to_string()),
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
        app_data_dir.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db.clone(),
            account_id,
            Db::connect(&account_paths.sqlite_path).await.unwrap(),
            account_paths.sqlite_path.to_string_lossy().into_owned(),
            account_paths.vector_path.to_string_lossy().into_owned(),
        ),
    );
    secret_store.fail_delete.store(true, Ordering::SeqCst);

    assert!(
        startools_lib::commands::purge_current_account_and_sign_out_payload(&state)
            .await
            .is_err()
    );

    assert!(account_root.join("marker.txt").exists());
    assert!(controller_db
        .account_by_github_user_id(1000001)
        .await
        .unwrap()
        .is_some());
    assert!(state.mounted_account().is_some());
    let _ = fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn new_account_sign_in_creates_fresh_account_library_without_copying_legacy_data() {
    let app_data_dir = unique_temp_path("fresh-account-storage");
    let legacy_sqlite = app_data_dir.join("startools.sqlite");
    let legacy_vectors = app_data_dir.join("startools-search.lancedb");

    fs::create_dir_all(&legacy_vectors).unwrap();
    fs::write(&legacy_sqlite, b"legacy-sqlite").unwrap();
    fs::write(legacy_vectors.join("segment.bin"), b"legacy-vector").unwrap();

    let paths = ensure_account_storage_initialized(&app_data_dir, "22222222")
        .await
        .unwrap();

    assert!(paths.sqlite_path.exists());
    assert!(paths.vector_path.exists());
    assert!(legacy_sqlite.exists());
    assert!(legacy_vectors.exists());

    let _ = fs::remove_file(paths.sqlite_path);
    let _ = fs::remove_dir_all(paths.vector_path.parent().unwrap());
    let _ = fs::remove_file(legacy_sqlite);
    let _ = fs::remove_dir_all(legacy_vectors);
}
