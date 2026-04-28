use startools_lib::{
    activity::load_activity_center_payload_for_state,
    app_state::{AppState, MountedAccountState},
    storage::{
        search::{EmbeddingIndexJobInput, EmbeddingIndexJobStatus},
        Db, RepositoryInput, SettingsInput,
    },
};

fn test_repository_input(account_id: i64, github_id: i64) -> RepositoryInput {
    RepositoryInput {
        account_id,
        github_id,
        name: format!("repo-{github_id}"),
        full_name: format!("owner/repo-{github_id}"),
        owner_login: "owner".to_string(),
        owner_type: Some("User".to_string()),
        description: Some("Test repository".to_string()),
        topics: vec!["rust".to_string()],
        language: Some("Rust".to_string()),
        license: Some("MIT".to_string()),
        visibility: Some("public".to_string()),
        archived: Some(false),
        disabled: Some(false),
        is_fork: Some(false),
        default_branch: Some("main".to_string()),
        homepage: None,
        stargazers_count: 10,
        watchers_count: 10,
        forks_count: 1,
        open_issues_count: Some(0),
        size: Some(123),
        starred_at: Some("2026-04-01T10:00:00Z".to_string()),
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-01-01T00:00:00Z".to_string()),
        pushed_at: Some("2026-01-02T00:00:00Z".to_string()),
        has_issues: Some(true),
        has_discussions: Some(false),
        has_wiki: Some(true),
        has_pages: Some(false),
        html_url: format!("https://github.com/owner/repo-{github_id}"),
        is_starred: true,
    }
}

fn state_with_account(controller_db: Db, account_db: Db) -> AppState {
    AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite",
        MountedAccountState::new(controller_db, 1, account_db, "account.sqlite", "vectors"),
    )
}

#[tokio::test]
async fn activity_center_reports_embedding_waiting_for_analysis() {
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
        account_db
            .upsert_repository(test_repository_input(account_id, github_id))
            .await
            .unwrap();
    }
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            status: EmbeddingIndexJobStatus::Running,
            total_count: 2,
            completed_count: 0,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();

    let state = state_with_account(controller_db, account_db);
    let payload = load_activity_center_payload_for_state(&state)
        .await
        .unwrap();

    let item = payload
        .items
        .iter()
        .find(|item| item.kind == "embedding_index")
        .unwrap();
    assert_eq!(item.status, "waiting");
    assert!(item.detail.contains("Waiting for repository analysis"));
    assert_eq!(item.progress.as_ref().unwrap().completed, 0);
    assert_eq!(item.progress.as_ref().unwrap().total, 2);
}
