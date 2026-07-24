use startools_lib::search::local_model_manager::{
    delete_local_model_cache_for_app_data_dir, local_model_statuses_for_app_data_dir,
    supported_local_models_for_app_data_dir,
};
use std::path::{Path, PathBuf};

fn write_runtime_catalog(app_data_dir: &Path, catalog_fixture: &str) {
    std::fs::create_dir_all(app_data_dir).unwrap();
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        catalog_fixture,
    )
    .unwrap();
}

fn unique_app_data_dir(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "startools-local-model-manager-test-{label}-{}",
        uuid::Uuid::new_v4()
    ))
}

#[tokio::test]
async fn supported_local_models_expose_default_catalog_when_runtime_file_missing() {
    let app_data_dir = unique_app_data_dir("default-supported");

    let models = supported_local_models_for_app_data_dir(&app_data_dir)
        .await
        .unwrap();

    assert_eq!(models[0].id, "intfloat/multilingual-e5-small");
    assert_eq!(models[0].label, "Multilingual E5 Small");
    assert!(models[0].recommended);
    assert!(models.iter().any(|model| model.id == "BAAI/bge-m3"));
    assert!(models.iter().all(|model| !model.label.trim().is_empty()));

    let _ = std::fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn cache_probe_marks_missing_runtime_models_as_not_installed() {
    let app_data_dir = unique_app_data_dir("status-missing");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#,
    );
    let cache_dir = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("fastembed-cache");
    std::fs::create_dir_all(&cache_dir).unwrap();
    let statuses = local_model_statuses_for_app_data_dir(&app_data_dir, &cache_dir)
        .await
        .unwrap();

    assert!(statuses.iter().all(|status| !status.installed));
    assert!(statuses.iter().all(|status| status.downloaded_bytes == 0));
    assert_eq!(statuses.len(), 1);
    assert_eq!(statuses[0].id, "BAAI/bge-m3");

    let _ = std::fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn cache_probe_detects_hf_repo_layout_for_runtime_models_and_counts_blob_bytes_only() {
    let app_data_dir = unique_app_data_dir("status-bytes");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let cache_dir = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("fastembed-cache");
    let repo_dir = cache_dir.join("models--intfloat--multilingual-e5-small");
    let blobs_dir = repo_dir.join("blobs");
    let snapshots_dir = repo_dir.join("snapshots").join("revision-123");
    std::fs::create_dir_all(&blobs_dir).unwrap();
    std::fs::create_dir_all(&snapshots_dir).unwrap();

    std::fs::write(blobs_dir.join("blob-a"), [1_u8, 2, 3, 4]).unwrap();
    std::fs::write(blobs_dir.join("blob-b"), [5_u8, 6, 7]).unwrap();
    std::fs::write(snapshots_dir.join("config.json"), [9_u8; 32]).unwrap();

    let statuses = local_model_statuses_for_app_data_dir(&app_data_dir, &cache_dir)
        .await
        .unwrap();
    let target = statuses
        .iter()
        .find(|status| status.id == "intfloat/multilingual-e5-small")
        .unwrap();

    assert!(!target.installed);
    assert_eq!(target.downloaded_bytes, 7);

    let _ = std::fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn cache_probe_detects_snapshot_only_windows_cache_layout() {
    let app_data_dir = unique_app_data_dir("status-snapshot-only");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let cache_dir = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("fastembed-cache");
    let model_dir = cache_dir.join("models--intfloat--multilingual-e5-small");
    let blobs_dir = model_dir.join("blobs");
    let snapshot_dir = model_dir.join("snapshots").join("revision-123");
    std::fs::create_dir_all(&blobs_dir).unwrap();
    std::fs::create_dir_all(&snapshot_dir).unwrap();

    std::fs::write(blobs_dir.join("model.lock"), []).unwrap();
    std::fs::write(snapshot_dir.join("model.onnx"), [1_u8; 128]).unwrap();
    std::fs::write(snapshot_dir.join("tokenizer.json"), [2_u8; 64]).unwrap();

    let statuses = local_model_statuses_for_app_data_dir(&app_data_dir, &cache_dir)
        .await
        .unwrap();
    let target = statuses
        .iter()
        .find(|status| status.id == "intfloat/multilingual-e5-small")
        .unwrap();

    assert!(target.installed);
    assert_eq!(target.downloaded_bytes, 192);

    let _ = std::fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn cache_probe_rejects_zero_byte_model_artifacts() {
    let app_data_dir = unique_app_data_dir("status-empty-artifact");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let cache_dir = app_data_dir.join("fastembed-cache");
    let snapshot_dir = cache_dir
        .join("models--intfloat--multilingual-e5-small")
        .join("snapshots")
        .join("revision-123");
    std::fs::create_dir_all(&snapshot_dir).unwrap();
    std::fs::write(snapshot_dir.join("model.onnx"), []).unwrap();

    let statuses = local_model_statuses_for_app_data_dir(&app_data_dir, &cache_dir)
        .await
        .unwrap();
    assert!(!statuses[0].installed);
    let _ = std::fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn delete_local_model_removes_cached_files_for_runtime_catalog_models() {
    let app_data_dir = unique_app_data_dir("delete-installed");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let cache_dir = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("fastembed-cache");
    std::fs::create_dir_all(&cache_dir).unwrap();

    let blobs_dir = cache_dir
        .join("models--intfloat--multilingual-e5-small")
        .join("blobs");
    std::fs::create_dir_all(&blobs_dir).unwrap();
    std::fs::write(blobs_dir.join("blob-a"), [1_u8, 2, 3, 4]).unwrap();

    delete_local_model_cache_for_app_data_dir(
        "intfloat/multilingual-e5-small",
        &app_data_dir,
        &cache_dir,
    )
    .await
    .unwrap();

    let statuses = local_model_statuses_for_app_data_dir(&app_data_dir, &cache_dir)
        .await
        .unwrap();
    assert!(statuses
        .iter()
        .any(|item| item.id == "intfloat/multilingual-e5-small" && !item.installed));

    let _ = std::fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn delete_local_model_rejects_unsupported_runtime_catalog_model_id() {
    let app_data_dir = unique_app_data_dir("delete-unknown");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#,
    );
    let cache_dir = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("fastembed-cache");
    std::fs::create_dir_all(&cache_dir).unwrap();

    let err =
        delete_local_model_cache_for_app_data_dir("not-a-real-model", &app_data_dir, &cache_dir)
            .await
            .unwrap_err();

    assert!(err
        .to_string()
        .contains("unsupported local embedding model 'not-a-real-model'"));

    let _ = std::fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn supported_local_models_use_runtime_catalog_entries() {
    let app_data_dir = unique_app_data_dir("runtime-supported");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#,
    );

    let models = supported_local_models_for_app_data_dir(&app_data_dir)
        .await
        .unwrap();

    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id, "BAAI/bge-m3");
    assert_eq!(models[0].label, "BGE M3");
    assert!(models[0].recommended);

    let _ = std::fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn delete_local_model_rejects_builtin_id_not_in_runtime_catalog() {
    let app_data_dir = unique_app_data_dir("runtime-delete");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"BAAI/bge-m3","label":"BGE M3","recommended":true}]}"#,
    );
    let cache_dir = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("fastembed-cache");
    std::fs::create_dir_all(&cache_dir).unwrap();

    let err = delete_local_model_cache_for_app_data_dir(
        "intfloat/multilingual-e5-small",
        &app_data_dir,
        &cache_dir,
    )
    .await
    .unwrap_err();

    assert!(err
        .to_string()
        .contains("unsupported local embedding model 'intfloat/multilingual-e5-small'"));

    let _ = std::fs::remove_dir_all(app_data_dir);
}
