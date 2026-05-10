use serde_json::json;
use startools_lib::{
    activity::load_activity_center_payload_for_state,
    ai::RepoAnalysisOutput,
    app_state::{AppState, MountedAccountState},
    search::local_embedding_runtime::local_embedding_cache_dir_from_data_dir,
    storage::{
        search::{
            EmbeddingIndexJobInput, EmbeddingIndexJobStatus, RepoEmbeddingStatusInput,
            RepoEmbeddingStatusKind, VectorIndexStateInput, VectorIndexStatus,
        },
        Db, JobInput, JobItemInput, JobKind, JobStage, JobStatus, NewSyncRun, RepositoryInput,
        SettingsInput, SyncRunStage, SyncTriggerSource,
    },
};
use std::{fs, path::PathBuf};
use uuid::Uuid;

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

fn sample_output(summary: &str) -> RepoAnalysisOutput {
    RepoAnalysisOutput {
        summary: summary.to_string(),
        domains: vec!["tooling".to_string()],
        tech_stack: vec!["Rust".to_string()],
        use_cases: vec!["analysis".to_string()],
        maturity: "stable".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score: 80,
        activity_score: 70,
        risk_level: "low".to_string(),
        risk_notes: vec![],
        adoption_suggestion: "Use when relevant".to_string(),
        alternatives_or_related: vec![],
        recommended_for: vec!["Rust teams".to_string()],
        not_recommended_for: vec![],
    }
}

#[tokio::test]
async fn activity_center_reports_embedding_waiting_for_analysis() {
    let root = unique_temp_path("embedding-waiting");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Small","recommended":true},{"id":"intfloat/multilingual-e5-base","label":"Base","recommended":false}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-small");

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
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-local-fastembed-intfloat-multilingual-e5-small".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-small".to_string(),
            embedding_dim: Some(384),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 0,
            completed_count: 0,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_vector_index_state(VectorIndexStateInput {
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-small".to_string(),
            status: VectorIndexStatus::Ready,
            total_repositories: 2,
            indexed_repositories: 2,
            last_error: None,
        })
        .await
        .unwrap();

    let state = state_with_account(controller_db, account_db)
        .with_local_embedding_data_dir(&local_embedding_data_dir);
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
    let embedding = payload.embedding.unwrap();
    assert_eq!(
        embedding.desired_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );
    assert_eq!(
        embedding.search_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert_eq!(embedding.progress.as_ref().unwrap().label, "0 / 2");
    assert!(embedding.pending_promotion);

    let _ = fs::remove_dir_all(root);
}

fn unique_temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("startools-activity-{label}-{}", Uuid::new_v4()))
}

fn write_runtime_catalog(app_data_dir: &std::path::Path, catalog_fixture: &str) {
    fs::create_dir_all(app_data_dir).unwrap();
    fs::write(
        app_data_dir.join("local-embedding-models.json"),
        catalog_fixture,
    )
    .unwrap();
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

#[tokio::test]
async fn activity_center_ignores_legacy_sync_runs() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    let run_id = account_db
        .create_sync_run(NewSyncRun {
            account_id,
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();
    account_db
        .update_sync_run_progress(run_id, SyncRunStage::FetchingStars, 1, 10, 7, 0, 0, 0)
        .await
        .unwrap();
    account_db
        .finish_sync_run_failed(run_id, "network failed")
        .await
        .unwrap();

    let state = state_with_account(controller_db, account_db);
    let payload = load_activity_center_payload_for_state(&state)
        .await
        .unwrap();

    assert!(payload.items.iter().all(|item| item.kind != "sync"));
    assert_eq!(payload.summary.active_count, 0);
    assert_eq!(payload.summary.failed_count, 0);
}

#[tokio::test]
async fn activity_embedding_summary_does_not_report_uninstalled_active_model_as_searchable() {
    let root = unique_temp_path("uninstalled-active-model");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Small","recommended":true},{"id":"intfloat/multilingual-e5-base","label":"Base","recommended":false}]}"#,
    );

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
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            status: EmbeddingIndexJobStatus::Running,
            total_count: 1,
            completed_count: 0,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-local-fastembed-intfloat-multilingual-e5-small".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-small".to_string(),
            embedding_dim: Some(384),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 0,
            completed_count: 0,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();

    let state = state_with_account(controller_db, account_db)
        .with_local_embedding_data_dir(&local_embedding_data_dir);
    let payload = load_activity_center_payload_for_state(&state)
        .await
        .unwrap();

    let embedding = payload.embedding.unwrap();
    assert_eq!(embedding.active_search_available, false);
    assert_eq!(embedding.search_model, None);
    assert_eq!(
        embedding.search_unavailable_reason.as_deref(),
        Some("active_model_not_installed")
    );

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn activity_embedding_summary_reports_search_available_during_partial_index_build() {
    let root = unique_temp_path("partial-active-index");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Small","recommended":true}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-small");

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
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();

    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    let embedded_repo = account_db
        .upsert_repository(test_repository_input(account_id, 221))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(embedded_repo, &sample_output("indexed"))
        .await
        .unwrap();
    let pending_repo = account_db
        .upsert_repository(test_repository_input(account_id, 222))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(pending_repo, &sample_output("pending"))
        .await
        .unwrap();
    account_db
        .upsert_repo_embedding_status(RepoEmbeddingStatusInput {
            repo_id: embedded_repo,
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-small".to_string(),
            embedding_dim: Some(384),
            embedding_text_hash: "hash-221".to_string(),
            status: RepoEmbeddingStatusKind::Embedded,
            error_message: None,
        })
        .await
        .unwrap();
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
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-local-fastembed-intfloat-multilingual-e5-small".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-small".to_string(),
            embedding_dim: Some(384),
            status: EmbeddingIndexJobStatus::Running,
            total_count: 2,
            completed_count: 1,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();

    let state = state_with_account(controller_db, account_db)
        .with_local_embedding_data_dir(&local_embedding_data_dir);
    let payload = load_activity_center_payload_for_state(&state)
        .await
        .unwrap();

    let embedding = payload.embedding.unwrap();
    assert_eq!(embedding.active_search_available, true);
    assert_eq!(
        embedding.search_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert_eq!(embedding.search_unavailable_reason, None);

    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn activity_center_keeps_vector_index_running_when_failed_repo_is_requeued() {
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
    let repository_id = account_db
        .upsert_repository(test_repository_input(account_id, 301))
        .await
        .unwrap();
    account_db
        .upsert_repo_analysis(repository_id, &sample_output("failed then retried"))
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            status: EmbeddingIndexJobStatus::Running,
            total_count: 1,
            completed_count: 0,
            failed_count: 1,
            error_message: Some("previous embedding failed".to_string()),
        })
        .await
        .unwrap();
    account_db
        .upsert_repo_embedding_status(RepoEmbeddingStatusInput {
            repo_id: repository_id,
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            embedding_text_hash: "old-hash".to_string(),
            status: RepoEmbeddingStatusKind::Failed,
            error_message: Some("previous embedding failed".to_string()),
        })
        .await
        .unwrap();
    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    account_db
        .upsert_job(JobInput {
            id: job_id.to_string(),
            account_id: Some(account_id),
            kind: JobKind::EmbeddingIndex,
            status: JobStatus::Running,
            stage: JobStage::EmbeddingPreparing.as_str().to_string(),
            title: "Vector index".to_string(),
            message: Some("Retrying vector index".to_string()),
            current_count: 0,
            total_count: 1,
            failed_count: 0,
            payload_json: json!({
                "embedding_provider": "local-fastembed",
                "embedding_model": "intfloat/multilingual-e5-base"
            }),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    account_db
        .upsert_job_item(JobItemInput {
            id: format!("{job_id}:repo:{repository_id}"),
            job_id: job_id.to_string(),
            account_id: Some(account_id),
            kind: JobKind::EmbeddingIndex,
            target_type: "repository".to_string(),
            target_id: repository_id.to_string(),
            target_label: Some("owner/repo-301".to_string()),
            status: JobStatus::Pending,
            stage: JobStage::EmbeddingPreparing.as_str().to_string(),
            payload_json: json!({
                "repository_id": repository_id,
                "embedding_provider": "local-fastembed",
                "embedding_model": "intfloat/multilingual-e5-base"
            }),
            result_json: None,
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
    assert_eq!(item.status, "running");
    assert_eq!(item.severity, "info");
    assert_eq!(payload.summary.active_count, 1);
    assert_eq!(payload.summary.failed_count, 0);
}

#[tokio::test]
async fn activity_center_prefers_unified_embedding_job_progress_over_legacy_job_row() {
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
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 10,
            completed_count: 10,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();
    let job_id = "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base";
    account_db
        .upsert_job(JobInput {
            id: job_id.to_string(),
            account_id: Some(account_id),
            kind: JobKind::EmbeddingIndex,
            status: JobStatus::Running,
            stage: JobStage::EmbeddingGenerating.as_str().to_string(),
            title: "Vector index".to_string(),
            message: Some("Building vector index for intfloat/multilingual-e5-base".to_string()),
            current_count: 1,
            total_count: 3,
            failed_count: 0,
            payload_json: json!({
                "embedding_provider": "local-fastembed",
                "embedding_model": "intfloat/multilingual-e5-base"
            }),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    for (repo_id, status) in [
        (1, JobStatus::Succeeded),
        (2, JobStatus::Running),
        (3, JobStatus::Pending),
    ] {
        account_db
            .upsert_job_item(JobItemInput {
                id: format!("{job_id}:repo:{repo_id}"),
                job_id: job_id.to_string(),
                account_id: Some(account_id),
                kind: JobKind::EmbeddingIndex,
                target_type: "repository".to_string(),
                target_id: repo_id.to_string(),
                target_label: Some(format!("owner/repo-{repo_id}")),
                status,
                stage: JobStage::EmbeddingGenerating.as_str().to_string(),
                payload_json: json!({
                    "repository_id": repo_id,
                    "embedding_provider": "local-fastembed",
                    "embedding_model": "intfloat/multilingual-e5-base"
                }),
                result_json: None,
                error_message: None,
            })
            .await
            .unwrap();
    }

    let state = state_with_account(controller_db, account_db);
    let payload = load_activity_center_payload_for_state(&state)
        .await
        .unwrap();

    let item = payload
        .items
        .iter()
        .find(|item| item.kind == "embedding_index")
        .unwrap();
    assert_eq!(item.status, "running");
    assert_eq!(item.progress.as_ref().unwrap().completed, 1);
    assert_eq!(item.progress.as_ref().unwrap().total, 3);
    assert_eq!(item.progress.as_ref().unwrap().label, "1 / 3");
    assert_eq!(
        payload.summary.primary_label.as_deref(),
        Some("Vector index")
    );
    assert_eq!(
        payload.summary.primary_progress.as_ref().unwrap().label,
        "1 / 3"
    );
}
