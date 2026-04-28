use startools_lib::search::local_embedding_runtime::local_embedding_cache_dir_from_data_dir;
use startools_lib::search::vector_store_factory::{
    build_vector_store_from_embedding_model_with_local_embedding_data_dir,
    build_vector_store_from_settings,
    build_vector_store_from_settings_with_local_embedding_data_dir,
    vector_db_path_for_embedding_model,
};
use startools_lib::storage::AppSettings;
use std::{fs, path::PathBuf};
use uuid::Uuid;

fn default_settings() -> AppSettings {
    AppSettings {
        github_client_id: None,
        github_client_secret: None,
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
    }
}

fn temp_vector_db_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "startools-vector-store-factory-{label}-{}",
        Uuid::new_v4()
    ))
}

fn write_runtime_catalog(app_data_dir: &std::path::Path, catalog_fixture: &str) {
    fs::create_dir_all(app_data_dir).unwrap();
    fs::write(
        app_data_dir.join("local-embedding-models.json"),
        catalog_fixture,
    )
    .unwrap();
}

fn seed_installed_model_cache(app_data_dir: &std::path::Path, model_id: &str) {
    let model_dir_name = format!("models--{}", model_id.replace('/', "--"));
    let model_dir = local_embedding_cache_dir_from_data_dir(app_data_dir).join(model_dir_name);
    let blobs_dir = model_dir.join("blobs");
    fs::create_dir_all(&blobs_dir).unwrap();
    fs::write(blobs_dir.join("blob-a"), [1_u8, 2, 3, 4]).unwrap();
    let snapshot_dir = model_dir.join("snapshots").join("revision-1");
    fs::create_dir_all(&snapshot_dir).unwrap();
    fs::write(snapshot_dir.join("model.onnx"), [5_u8, 6, 7, 8]).unwrap();
}

#[test]
fn vector_db_path_is_scoped_by_embedding_provider_and_model() {
    let vector_root = PathBuf::from(r"C:\StarTools\accounts\1000001\vectors");

    let small = vector_db_path_for_embedding_model(
        &vector_root,
        "local-fastembed",
        "intfloat/multilingual-e5-small",
    );
    let base = vector_db_path_for_embedding_model(
        &vector_root,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
    );

    assert_ne!(small, base);
    assert_eq!(
        small,
        vector_root
            .join("indexes")
            .join("local-fastembed")
            .join("intfloat__multilingual-e5-small")
    );
    assert_eq!(
        base,
        vector_root
            .join("indexes")
            .join("local-fastembed")
            .join("intfloat__multilingual-e5-base")
    );
}

#[tokio::test]
async fn local_fastembed_factory_can_build_from_explicit_active_model() {
    let app_data_dir = temp_vector_db_path("explicit-active-model");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-base","label":"Multilingual E5 Base","recommended":true}]}"#,
    );
    seed_installed_model_cache(&app_data_dir, "intfloat/multilingual-e5-base");
    let vector_root = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("vectors");

    let store = build_vector_store_from_embedding_model_with_local_embedding_data_dir(
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        None,
        None,
        &vector_root.to_string_lossy(),
        &app_data_dir,
    )
    .await
    .unwrap();

    assert!(store.is_some());
}

#[tokio::test]
async fn local_fastembed_accepts_model_without_embedding_api_key() {
    let settings = AppSettings {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        ..default_settings()
    };
    let app_data_dir = temp_vector_db_path("local-installed-root");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let vector_db_path = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("vectors");
    seed_installed_model_cache(&app_data_dir, "intfloat/multilingual-e5-small");

    let vector_store = build_vector_store_from_settings_with_local_embedding_data_dir(
        Some(&settings),
        &vector_db_path.to_string_lossy(),
        &app_data_dir,
    )
    .await
    .expect("factory should accept local-fastembed without an api key");

    assert!(vector_store.is_some());

    let _ = fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn local_fastembed_requires_installed_cache_before_factory_returns_store() {
    let settings = AppSettings {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        ..default_settings()
    };
    let app_data_dir = temp_vector_db_path("local-missing-root");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let vector_db_path = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("vectors");

    let vector_store = build_vector_store_from_settings_with_local_embedding_data_dir(
        Some(&settings),
        &vector_db_path.to_string_lossy(),
        &app_data_dir,
    )
    .await
    .expect("factory should ignore uninstalled local-fastembed models");

    assert!(vector_store.is_none());

    let _ = fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn unsupported_local_fastembed_model_returns_none() {
    let settings = AppSettings {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("not-a-real-model".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        ..default_settings()
    };

    let vector_store = build_vector_store_from_settings(Some(&settings), "sqlite:///tmp/vector.db")
        .await
        .expect("factory should ignore unsupported local-fastembed models");

    assert!(vector_store.is_none());
}

#[tokio::test]
async fn openai_compatible_still_requires_embedding_api_key() {
    let settings = AppSettings {
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: None,
        embedding_model: Some("text-embedding-3-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        ..default_settings()
    };

    let vector_store = build_vector_store_from_settings(Some(&settings), "sqlite:///tmp/vector.db")
        .await
        .expect("factory should handle openai-compatible settings");

    assert!(vector_store.is_none());
}

#[tokio::test]
async fn local_fastembed_allows_only_runtime_catalog_ids() {
    let settings = AppSettings {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("Alibaba-NLP/gte-base-en-v1.5".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        ..default_settings()
    };
    let app_data_dir = temp_vector_db_path("runtime-allowed");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"Alibaba-NLP/gte-base-en-v1.5","label":"GTE Base EN v1.5","recommended":true}]}"#,
    );
    let vector_db_path = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("vectors");
    seed_installed_model_cache(&app_data_dir, "Alibaba-NLP/gte-base-en-v1.5");

    let vector_store = build_vector_store_from_settings_with_local_embedding_data_dir(
        Some(&settings),
        &vector_db_path.to_string_lossy(),
        &app_data_dir,
    )
    .await
    .expect("factory should accept runtime-catalog local-fastembed models");

    assert!(vector_store.is_some());

    let _ = fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn local_fastembed_rejects_installed_model_missing_from_runtime_catalog() {
    let settings = AppSettings {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        ..default_settings()
    };
    let app_data_dir = temp_vector_db_path("runtime-missing");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"Alibaba-NLP/gte-base-en-v1.5","label":"GTE Base EN v1.5","recommended":true}]}"#,
    );
    let vector_db_path = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("vectors");
    seed_installed_model_cache(&app_data_dir, "intfloat/multilingual-e5-small");

    let vector_store = build_vector_store_from_settings_with_local_embedding_data_dir(
        Some(&settings),
        &vector_db_path.to_string_lossy(),
        &app_data_dir,
    )
    .await
    .expect("factory should ignore local-fastembed models missing from runtime catalog");

    assert!(vector_store.is_none());

    let _ = fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn local_fastembed_uses_shared_cache_when_vector_path_is_not_in_account_layout() {
    let settings = AppSettings {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        ..default_settings()
    };
    let vector_root = temp_vector_db_path("invalid-layout");
    write_runtime_catalog(
        &vector_root,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#,
    );
    let vector_db_path = vector_root.join("vectors");
    seed_installed_model_cache(&vector_root, "intfloat/multilingual-e5-small");

    let vector_store = build_vector_store_from_settings_with_local_embedding_data_dir(
        Some(&settings),
        &vector_db_path.to_string_lossy(),
        &vector_root,
    )
    .await
    .expect("factory should use shared local-fastembed cache");

    assert!(vector_store.is_some());

    let _ = fs::remove_dir_all(vector_root);
}
