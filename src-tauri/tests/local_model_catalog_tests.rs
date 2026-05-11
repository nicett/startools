#![allow(clippy::await_holding_lock)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use startools_lib::search::local_model_catalog::{
    catalog_fallback_message, load_local_model_catalog, set_local_model_catalog_fallback_logger,
    LocalModelCatalog,
};

fn unique_temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "startools-local-model-catalog-{label}-{}",
        uuid::Uuid::new_v4()
    ))
}

fn catalog_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    match LOCK.get_or_init(|| Mutex::new(())).lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

async fn built_in_default_catalog() -> LocalModelCatalog {
    let app_data_dir = unique_temp_path("catalog-defaults");
    load_local_model_catalog(&app_data_dir).await.unwrap()
}

#[test]
fn catalog_fallback_message_includes_path_and_reason() {
    let catalog_path = unique_temp_path("catalog-log").join("local-embedding-models.json");
    let message = catalog_fallback_message(&catalog_path, "invalid JSON");

    assert!(message.contains(catalog_path.to_string_lossy().as_ref()));
    assert!(message.contains("invalid JSON"));
}

#[tokio::test]
async fn creates_runtime_catalog_from_defaults_when_missing() {
    let app_data_dir = unique_temp_path("catalog-create");

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();
    let catalog_path = app_data_dir.join("local-embedding-models.json");
    let file_contents = std::fs::read_to_string(&catalog_path).unwrap();
    let reloaded_catalog: LocalModelCatalog = serde_json::from_str(&file_contents).unwrap();

    assert!(!catalog.models.is_empty());
    assert_eq!(catalog, reloaded_catalog);
    assert!(reloaded_catalog.models[0].recommended);
    assert_eq!(reloaded_catalog.models[0].total_bytes, Some(487_352_505));
}

#[tokio::test]
async fn uses_runtime_catalog_when_json_is_valid() {
    let app_data_dir = unique_temp_path("catalog-valid");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        r#"{"models":[{"id":"BAAI/bge-m3","label":"Custom BGE M3"}]}"#,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();

    assert_eq!(catalog.models.len(), 1);
    assert_eq!(catalog.models[0].id, "BAAI/bge-m3");
    assert_eq!(catalog.models[0].label, "Custom BGE M3");
    assert!(!catalog.models[0].recommended);
    assert_eq!(catalog.models[0].total_bytes, Some(2_284_711_286));
}

#[tokio::test]
async fn uses_runtime_catalog_total_bytes_when_provided() {
    let app_data_dir = unique_temp_path("catalog-total-bytes");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        r#"{"models":[{"id":"BAAI/bge-m3","label":"Custom BGE M3","total_bytes":12345}]}"#,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();

    assert_eq!(catalog.models[0].total_bytes, Some(12_345));
}

#[tokio::test]
async fn falls_back_to_defaults_when_persisting_default_catalog_fails() {
    let _guard = catalog_test_lock();
    let app_data_dir = unique_temp_path("catalog-persist-failure");
    std::fs::create_dir_all(app_data_dir.parent().unwrap()).unwrap();
    std::fs::write(&app_data_dir, b"not a directory").unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();

    assert_eq!(catalog, built_in_default_catalog().await);
}

#[tokio::test]
async fn falls_back_to_defaults_when_json_is_invalid() {
    let _guard = catalog_test_lock();
    let app_data_dir = unique_temp_path("catalog-invalid");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    let original_contents = r#"{not-json"#;
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        original_contents,
    )
    .unwrap();

    let captured_messages = Arc::new(Mutex::new(Vec::new()));
    let captured_messages_for_logger = Arc::clone(&captured_messages);
    set_local_model_catalog_fallback_logger(Some(Arc::new(move |message| {
        captured_messages_for_logger
            .lock()
            .unwrap()
            .push(message.to_string());
    })));

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();
    set_local_model_catalog_fallback_logger(None);
    let fallback_file_contents =
        std::fs::read_to_string(app_data_dir.join("local-embedding-models.json")).unwrap();

    assert_eq!(catalog, built_in_default_catalog().await);
    assert_eq!(fallback_file_contents, original_contents);
    assert_eq!(captured_messages.lock().unwrap().len(), 1);
    assert!(captured_messages.lock().unwrap()[0].contains("invalid JSON"));
    assert!(captured_messages.lock().unwrap()[0].contains("local-embedding-models.json"));
}

#[tokio::test]
async fn trims_ids_and_labels_from_valid_catalog_entries() {
    let app_data_dir = unique_temp_path("catalog-trim");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        r#"{"models":[{"id":" BAAI/bge-m3 ","label":" Custom Label ","recommended":true}]}"#,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();

    assert_eq!(catalog.models.len(), 1);
    assert_eq!(catalog.models[0].id, "BAAI/bge-m3");
    assert_eq!(catalog.models[0].label, "Custom Label");
}

#[tokio::test]
async fn falls_back_to_defaults_when_catalog_has_empty_model_id() {
    let _guard = catalog_test_lock();
    let app_data_dir = unique_temp_path("catalog-empty-id");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    let original_contents = r#"{"models":[{"id":"   ","label":"Empty"}]}"#;
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        original_contents,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();
    let fallback_file_contents =
        std::fs::read_to_string(app_data_dir.join("local-embedding-models.json")).unwrap();

    assert_eq!(catalog, built_in_default_catalog().await);
    assert_eq!(fallback_file_contents, original_contents);
}

#[tokio::test]
async fn falls_back_to_defaults_when_catalog_has_duplicate_ids_after_trimming() {
    let _guard = catalog_test_lock();
    let app_data_dir = unique_temp_path("catalog-duplicate-id");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    let original_contents = r#"{"models":[
            {"id":"custom/model","label":"One"},
            {"id":" custom/model ","label":"Two"}
        ]}"#;
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        original_contents,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();
    let fallback_file_contents =
        std::fs::read_to_string(app_data_dir.join("local-embedding-models.json")).unwrap();

    assert_eq!(catalog, built_in_default_catalog().await);
    assert_eq!(fallback_file_contents, original_contents);
}

#[tokio::test]
async fn falls_back_to_defaults_when_catalog_has_traversal_like_model_id() {
    let _guard = catalog_test_lock();
    let app_data_dir = unique_temp_path("catalog-traversal-id");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    let original_contents =
        r#"{"models":[{"id":"../BAAI/bge-m3","label":"Traversal Attempt","recommended":true}]}"#;
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        original_contents,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();
    let fallback_file_contents =
        std::fs::read_to_string(app_data_dir.join("local-embedding-models.json")).unwrap();

    assert_eq!(catalog, built_in_default_catalog().await);
    assert_eq!(fallback_file_contents, original_contents);
}

#[tokio::test]
async fn falls_back_to_defaults_when_catalog_has_unsupported_fastembed_model_id() {
    let _guard = catalog_test_lock();
    let app_data_dir = unique_temp_path("catalog-unsupported-id");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    let original_contents =
        r#"{"models":[{"id":"custom/model","label":"Unsupported","recommended":true}]}"#;
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        original_contents,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();
    let fallback_file_contents =
        std::fs::read_to_string(app_data_dir.join("local-embedding-models.json")).unwrap();

    assert_eq!(catalog, built_in_default_catalog().await);
    assert_eq!(fallback_file_contents, original_contents);
}

#[tokio::test]
async fn falls_back_to_defaults_when_catalog_has_empty_label_after_trimming() {
    let _guard = catalog_test_lock();
    let app_data_dir = unique_temp_path("catalog-empty-label");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    let original_contents = r#"{"models":[{"id":"BAAI/bge-m3","label":"   ","recommended":true}]}"#;
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        original_contents,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();
    let fallback_file_contents =
        std::fs::read_to_string(app_data_dir.join("local-embedding-models.json")).unwrap();

    assert_eq!(catalog, built_in_default_catalog().await);
    assert_eq!(fallback_file_contents, original_contents);
}
