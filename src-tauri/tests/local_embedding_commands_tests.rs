use startools_lib::activity_events::{
    ActivityEventKind, ActivityEventPayload, ActivityEventSink, ActivityEventStage,
    ActivityEventStatus,
};
use startools_lib::app_state::{AppState, MountedAccountState};
use startools_lib::commands::{
    delete_local_embedding_model_payload_for_state,
    get_local_embedding_model_install_progress_payload_for_state,
    get_local_embedding_models_payload_for_state, install_local_embedding_model_payload_for_state,
    install_local_embedding_model_payload_with_installer_for_test,
};
use startools_lib::error::AppResult;
use startools_lib::storage::repositories::ensure_account_storage_initialized;
use startools_lib::storage::{Db, SettingsInput};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

fn unique_temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "startools-local-embedding-command-test-{label}-{}",
        Uuid::new_v4()
    ))
}

async fn seeded_state_with_runtime_catalog(
    label: &str,
    catalog_fixture: &str,
    selected_model: Option<&str>,
) -> (AppState, PathBuf) {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let app_data_dir = unique_temp_path(label);
    let local_embedding_data_dir = app_data_dir.join("startools-data");
    std::fs::create_dir_all(&local_embedding_data_dir).unwrap();
    std::fs::write(
        local_embedding_data_dir.join("local-embedding-models.json"),
        catalog_fixture,
    )
    .unwrap();
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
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
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: selected_model.map(str::to_string),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();

    let state = AppState::with_mounted_account(
        controller_db.clone(),
        app_data_dir
            .join("controller.sqlite")
            .to_string_lossy()
            .into_owned(),
        MountedAccountState::new(
            controller_db,
            account_id,
            Db::connect(&account_paths.sqlite_path).await.unwrap(),
            account_paths.sqlite_path.to_string_lossy().into_owned(),
            account_paths.vector_path.to_string_lossy().into_owned(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir);

    (state, app_data_dir)
}

#[derive(Default)]
struct RecordingSink {
    payloads: Mutex<Vec<ActivityEventPayload>>,
}

impl RecordingSink {
    fn payloads(&self) -> Vec<ActivityEventPayload> {
        self.payloads
            .lock()
            .expect("activity event payload lock poisoned")
            .clone()
    }
}

impl ActivityEventSink for RecordingSink {
    fn emit_activity_event(&self, payload: ActivityEventPayload) {
        self.payloads
            .lock()
            .expect("activity event payload lock poisoned")
            .push(payload);
    }
}

async fn fake_successful_install(
    model_id: String,
    _local_embedding_data_dir: PathBuf,
    cache_dir: PathBuf,
) -> AppResult<()> {
    let model_dir = cache_dir.join("models--intfloat--multilingual-e5-small");
    fs::create_dir_all(model_dir.join("snapshots/test")).unwrap();
    fs::write(model_dir.join("snapshots/test/model.safetensors"), b"model").unwrap();
    assert_eq!(model_id, "intfloat/multilingual-e5-small");
    Ok(())
}

#[tokio::test]
async fn local_embedding_models_command_returns_supported_models() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let app_data_dir = unique_temp_path("list");
    let local_embedding_data_dir = app_data_dir.join("startools-data");
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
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

    let state = AppState::with_mounted_account(
        controller_db.clone(),
        app_data_dir
            .join("controller.sqlite")
            .to_string_lossy()
            .into_owned(),
        MountedAccountState::new(
            controller_db,
            account_id,
            Db::connect(&account_paths.sqlite_path).await.unwrap(),
            account_paths.sqlite_path.to_string_lossy().into_owned(),
            account_paths.vector_path.to_string_lossy().into_owned(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir);

    let payload = get_local_embedding_models_payload_for_state(&state)
        .await
        .unwrap();

    assert_eq!(payload.provider, "local-fastembed");
    assert_eq!(
        payload.selected_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert!(payload
        .models
        .iter()
        .any(|model| model.id == "intfloat/multilingual-e5-small" && model.selected));
    assert!(payload.models.iter().any(|model| model.id == "BAAI/bge-m3"));

    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn model_install_emits_activity_events() {
    let fixture = r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#;
    let (state, app_data_dir) = seeded_state_with_runtime_catalog(
        "runtime-install-events",
        fixture,
        Some("intfloat/multilingual-e5-small"),
    )
    .await;
    let sink = Arc::new(RecordingSink::default());
    state.set_activity_event_sink(sink.clone());

    install_local_embedding_model_payload_with_installer_for_test(
        &state,
        "intfloat/multilingual-e5-small",
        fake_successful_install,
    )
    .await
    .unwrap();

    let payloads = sink.payloads();
    let starting = payloads
        .iter()
        .find(|payload| payload.stage == ActivityEventStage::ModelDownloadStarting)
        .expect("model download starting event");
    let finished = payloads
        .iter()
        .find(|payload| payload.stage == ActivityEventStage::ModelDownloadFinished)
        .expect("model download finished event");

    assert_eq!(starting.kind, ActivityEventKind::ModelDownload);
    assert_eq!(starting.status, ActivityEventStatus::Running);
    assert_eq!(
        starting.job_id,
        "model-download:intfloat/multilingual-e5-small"
    );
    assert_eq!(
        starting.embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert_eq!(finished.kind, ActivityEventKind::ModelDownload);
    assert_eq!(finished.status, ActivityEventStatus::Completed);
    assert_eq!(
        finished.job_id,
        "model-download:intfloat/multilingual-e5-small"
    );
    assert_eq!(
        finished.embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );

    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn install_local_embedding_model_command_rejects_unknown_model() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let app_data_dir = unique_temp_path("install-unknown");
    let local_embedding_data_dir = app_data_dir.join("startools-data");
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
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

    let state = AppState::with_mounted_account(
        controller_db.clone(),
        app_data_dir
            .join("controller.sqlite")
            .to_string_lossy()
            .into_owned(),
        MountedAccountState::new(
            controller_db,
            account_id,
            Db::connect(&account_paths.sqlite_path).await.unwrap(),
            account_paths.sqlite_path.to_string_lossy().into_owned(),
            account_paths.vector_path.to_string_lossy().into_owned(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir);

    let error = install_local_embedding_model_payload_for_state(&state, "not-a-real-model")
        .await
        .unwrap_err();

    assert!(error
        .to_string()
        .contains("unsupported local embedding model"));

    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn install_local_embedding_model_command_rejects_builtin_id_removed_from_runtime_catalog() {
    let fixture = r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#;
    let (state, app_data_dir) =
        seeded_state_with_runtime_catalog("runtime-install", fixture, Some("BAAI/bge-m3")).await;

    let error =
        install_local_embedding_model_payload_for_state(&state, "intfloat/multilingual-e5-small")
            .await
            .unwrap_err();

    assert!(error
        .to_string()
        .contains("unsupported local embedding model"));

    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn delete_local_embedding_model_command_rejects_unknown_model() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let app_data_dir = unique_temp_path("delete-unknown");
    let local_embedding_data_dir = app_data_dir.join("startools-data");
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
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

    let state = AppState::with_mounted_account(
        controller_db.clone(),
        app_data_dir
            .join("controller.sqlite")
            .to_string_lossy()
            .into_owned(),
        MountedAccountState::new(
            controller_db,
            account_id,
            Db::connect(&account_paths.sqlite_path).await.unwrap(),
            account_paths.sqlite_path.to_string_lossy().into_owned(),
            account_paths.vector_path.to_string_lossy().into_owned(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir);

    let error = delete_local_embedding_model_payload_for_state(&state, "not-a-real-model")
        .await
        .unwrap_err();

    assert!(error
        .to_string()
        .contains("unsupported local embedding model"));

    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn local_embedding_models_command_uses_runtime_catalog_entries() {
    let fixture = r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#;
    let (state, app_data_dir) =
        seeded_state_with_runtime_catalog("runtime-list", fixture, Some("BAAI/bge-m3")).await;

    let payload = get_local_embedding_models_payload_for_state(&state)
        .await
        .unwrap();

    assert_eq!(payload.models.len(), 1);
    assert_eq!(payload.models[0].id, "BAAI/bge-m3");
    assert_eq!(payload.models[0].label, "BGE M3");
    assert!(payload.models[0].recommended);
    assert!(payload.models[0].selected);

    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn local_embedding_model_install_progress_command_reports_downloaded_bytes() {
    let fixture = r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#;
    let (state, app_data_dir) =
        seeded_state_with_runtime_catalog("runtime-progress", fixture, Some("BAAI/bge-m3")).await;
    let blob_dir = state
        .local_embedding_data_dir()
        .join("fastembed-cache")
        .join("models--BAAI--bge-m3")
        .join("blobs");
    fs::create_dir_all(&blob_dir).unwrap();
    fs::write(blob_dir.join("partial.bin"), vec![0_u8; 2048]).unwrap();

    let payload =
        get_local_embedding_model_install_progress_payload_for_state(&state, "BAAI/bge-m3")
            .await
            .unwrap();

    assert_eq!(payload.model_id, "BAAI/bge-m3");
    assert!(!payload.installed);
    assert_eq!(payload.downloaded_bytes, 2048);

    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn delete_local_embedding_model_command_rejects_ids_not_in_runtime_catalog() {
    let fixture = r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#;
    let (state, app_data_dir) =
        seeded_state_with_runtime_catalog("runtime-delete", fixture, Some("BAAI/bge-m3")).await;

    let error =
        delete_local_embedding_model_payload_for_state(&state, "intfloat/multilingual-e5-small")
            .await
            .unwrap_err();

    assert!(error
        .to_string()
        .contains("unsupported local embedding model"));

    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn delete_local_embedding_model_rejects_the_configured_model() {
    let fixture = r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#;
    let (state, app_data_dir) =
        seeded_state_with_runtime_catalog("delete-configured", fixture, Some("BAAI/bge-m3")).await;

    let error = delete_local_embedding_model_payload_for_state(&state, "BAAI/bge-m3")
        .await
        .unwrap_err();

    assert!(error.to_string().contains("currently configured"));
    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn malformed_runtime_catalog_id_does_not_become_advertised_or_installable() {
    let fixture =
        r#"{"models":[{"id":"../BAAI/bge-m3","label":"Traversal Attempt","recommended":true}]}"#;
    let (state, app_data_dir) =
        seeded_state_with_runtime_catalog("runtime-malformed", fixture, None).await;

    let payload = get_local_embedding_models_payload_for_state(&state)
        .await
        .unwrap();

    assert!(payload
        .models
        .iter()
        .all(|model| model.id != "../BAAI/bge-m3"));
    assert!(payload
        .models
        .iter()
        .any(|model| model.id == "intfloat/multilingual-e5-small"));

    let error = install_local_embedding_model_payload_for_state(&state, "../BAAI/bge-m3")
        .await
        .unwrap_err();

    assert!(error
        .to_string()
        .contains("unsupported local embedding model"));

    let _ = fs::remove_dir_all(&app_data_dir);
}

#[tokio::test]
async fn local_embedding_models_command_omits_stale_selected_model_removed_from_runtime_catalog() {
    let fixture = r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#;
    let (state, app_data_dir) = seeded_state_with_runtime_catalog(
        "runtime-stale-selected",
        fixture,
        Some("intfloat/multilingual-e5-small"),
    )
    .await;

    let payload = get_local_embedding_models_payload_for_state(&state)
        .await
        .unwrap();

    assert_eq!(payload.selected_model, None);
    assert!(payload.models.iter().all(|model| !model.selected));
    assert_eq!(payload.models.len(), 1);
    assert_eq!(payload.models[0].id, "BAAI/bge-m3");

    let _ = fs::remove_dir_all(&app_data_dir);
}
