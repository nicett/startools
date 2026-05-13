use std::{fs, path::PathBuf};

use startools_lib::storage::{
    account_bootstrap::{
        bootstrap_account_storage, seed_controller_from_account_storage_if_needed,
    },
    settings::SettingsInput,
    Db,
};
use uuid::Uuid;

fn unique_temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "startools-account-bootstrap-{label}-{}",
        Uuid::new_v4()
    ))
}

fn remove_if_exists(path: &PathBuf) {
    if path.is_file() {
        let _ = fs::remove_file(path);
        return;
    }

    if path.is_dir() {
        let _ = fs::remove_dir_all(path);
    }
}

#[test]
fn bootstrap_migration_moves_legacy_shared_storage_into_nicett_account_directory() {
    let app_data_dir = unique_temp_path("move");
    let legacy_sqlite_path = app_data_dir.join("startools.sqlite");
    let legacy_vector_path = app_data_dir.join("startools-search.lancedb");
    let legacy_vector_nested_path = legacy_vector_path.join("segments");
    let target_account_dir = app_data_dir.join("accounts").join("1000001");
    let target_sqlite_path = target_account_dir.join("app.sqlite");
    let target_vector_path = target_account_dir.join("vectors");

    fs::create_dir_all(&legacy_vector_nested_path).unwrap();
    fs::write(&legacy_sqlite_path, b"legacy-sqlite").unwrap();
    fs::write(legacy_vector_path.join("root.bin"), b"vector-root").unwrap();
    fs::write(
        legacy_vector_nested_path.join("nested.bin"),
        b"vector-nested",
    )
    .unwrap();

    let paths = bootstrap_account_storage(&app_data_dir, 1000001, "nicett").unwrap();

    assert_eq!(paths.account_sqlite_path, target_sqlite_path);
    assert_eq!(paths.account_vector_path, target_vector_path);
    assert_eq!(
        fs::read(&paths.account_sqlite_path).unwrap(),
        b"legacy-sqlite"
    );
    assert_eq!(
        fs::read(
            paths
                .account_vector_path
                .join("segments")
                .join("nested.bin")
        )
        .unwrap(),
        b"vector-nested"
    );
    assert!(!legacy_sqlite_path.exists());
    assert!(!legacy_vector_path.exists());

    remove_if_exists(&app_data_dir);
}

#[test]
fn bootstrap_migration_is_idempotent_after_completion() {
    let app_data_dir = unique_temp_path("idempotent");
    let legacy_sqlite_path = app_data_dir.join("startools.sqlite");
    let legacy_vector_path = app_data_dir.join("startools-search.lancedb");

    fs::create_dir_all(&legacy_vector_path).unwrap();
    fs::write(&legacy_sqlite_path, b"legacy-sqlite").unwrap();
    fs::write(legacy_vector_path.join("segment.bin"), b"vector-root").unwrap();

    let first_paths = bootstrap_account_storage(&app_data_dir, 1000001, "nicett").unwrap();
    let second_paths = bootstrap_account_storage(&app_data_dir, 1000001, "nicett").unwrap();

    assert_eq!(
        first_paths.account_sqlite_path,
        second_paths.account_sqlite_path
    );
    assert_eq!(
        first_paths.account_vector_path,
        second_paths.account_vector_path
    );
    assert_eq!(
        fs::read(&second_paths.account_sqlite_path).unwrap(),
        b"legacy-sqlite"
    );
    assert_eq!(
        fs::read(second_paths.account_vector_path.join("segment.bin")).unwrap(),
        b"vector-root"
    );
    assert!(!legacy_sqlite_path.exists());
    assert!(!legacy_vector_path.exists());

    remove_if_exists(&app_data_dir);
}

#[tokio::test]
async fn bootstrap_migration_seeds_controller_state_from_legacy_account_storage() {
    let app_data_dir = unique_temp_path("seed-controller");
    let legacy_account_sqlite_path = app_data_dir
        .join("accounts")
        .join("1000001")
        .join("app.sqlite");
    fs::create_dir_all(legacy_account_sqlite_path.parent().unwrap()).unwrap();

    let account_db = Db::connect(&legacy_account_sqlite_path).await.unwrap();
    let legacy_account_id = account_db
        .upsert_account_identity(1000001, "nicett", "legacy-account-token")
        .await
        .unwrap();
    account_db
        .upsert_settings(SettingsInput {
            github_client_id: Some("Iv1.legacy".to_string()),
            github_client_secret: Some("legacy-secret".to_string()),
            github_token: Some("legacy-settings-token".to_string()),
            active_account_id: Some(legacy_account_id),
            chat_provider: Some("openai".to_string()),
            chat_base_url: Some("https://api.openai.com/v1".to_string()),
            chat_api_key: Some("chat-key".to_string()),
            chat_model: Some("gpt-4.1-mini".to_string()),
            embedding_provider: Some("openai".to_string()),
            embedding_base_url: Some("https://api.openai.com/v1".to_string()),
            embedding_api_key: Some("embed-key".to_string()),
            embedding_model: Some("text-embedding-3-small".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: Some(1.2),
            output_price_per_million: Some(2.4),
        })
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET github_token = ?1 WHERE id = ?2")
        .bind("legacy-account-token")
        .bind(legacy_account_id)
        .execute(account_db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE app_settings SET github_token = ?1 WHERE id = 1")
        .bind("legacy-settings-token")
        .execute(account_db.pool())
        .await
        .unwrap();

    let controller_db = Db::controller_in_memory().await.unwrap();
    let migrated = seed_controller_from_account_storage_if_needed(
        &controller_db,
        &legacy_account_sqlite_path,
        1000001,
        "nicett",
    )
    .await
    .unwrap();

    assert!(migrated);

    let current_account = controller_db.current_account().await.unwrap().unwrap();
    assert_eq!(current_account.github_user_id, 1000001);
    assert_eq!(current_account.github_login, "nicett");

    let settings = controller_db.get_settings().await.unwrap().unwrap();
    assert_eq!(settings.github_client_id.as_deref(), Some("Iv1.legacy"));
    assert_eq!(
        settings.github_token.as_deref(),
        Some("legacy-settings-token")
    );
    assert_eq!(settings.chat_model.as_deref(), Some("gpt-4.1-mini"));
    assert_eq!(
        settings.embedding_model.as_deref(),
        Some("text-embedding-3-small")
    );
    assert_eq!(settings.active_account_id, Some(current_account.id));

    remove_if_exists(&app_data_dir);
}
