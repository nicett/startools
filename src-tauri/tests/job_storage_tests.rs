use startools_lib::storage::{
    Db, JobCenterFilter, JobInput, JobItemInput, JobItemUpdateInput, JobKind, JobStage, JobStatus,
    JobUpdateInput,
};

#[tokio::test]
async fn migrations_create_unified_job_tables() {
    let db = Db::in_memory().await.unwrap();

    for table_name in ["jobs", "job_items", "job_locks", "job_events"] {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        )
        .bind(table_name)
        .fetch_one(db.pool())
        .await
        .unwrap();
        assert_eq!(count, 1, "{table_name} table should exist");
    }
}

#[tokio::test]
async fn controller_migrations_create_unified_job_tables() {
    let db = Db::controller_in_memory().await.unwrap();

    for table_name in ["jobs", "job_items", "job_locks", "job_events"] {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        )
        .bind(table_name)
        .fetch_one(db.pool())
        .await
        .unwrap();
        assert_eq!(count, 1, "{table_name} table should exist");
    }
}

#[tokio::test]
async fn job_storage_round_trips_lifecycle_and_locks() {
    let db = Db::in_memory().await.unwrap();

    let inserted = db
        .upsert_job(JobInput {
            id: "model-download:intfloat__multilingual-e5-small".to_string(),
            account_id: None,
            kind: JobKind::ModelDownload,
            status: JobStatus::Pending,
            stage: JobStage::ModelDownloadStarting.as_str().to_string(),
            title: "Model download".to_string(),
            message: Some("Queued model download".to_string()),
            current_count: 0,
            total_count: 100,
            failed_count: 0,
            payload_json: serde_json::json!({"model_id":"intfloat/multilingual-e5-small"}),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();

    assert_eq!(
        inserted.id,
        "model-download:intfloat__multilingual-e5-small"
    );
    assert!(db
        .try_acquire_job_lock(
            "model_download:intfloat__multilingual-e5-small",
            &inserted.id,
        )
        .await
        .unwrap());
    assert!(!db
        .try_acquire_job_lock(
            "model_download:intfloat__multilingual-e5-small",
            "another-job",
        )
        .await
        .unwrap());

    db.update_job(JobUpdateInput {
        id: inserted.id.clone(),
        status: JobStatus::Running,
        stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
        message: Some("Downloading model".to_string()),
        current_count: Some(50),
        total_count: Some(100),
        failed_count: None,
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    let jobs = db.job_center_rows(JobCenterFilter::All).await.unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].status, JobStatus::Running);
    assert_eq!(jobs[0].current_count, 50);

    db.release_job_lock(
        "model_download:intfloat__multilingual-e5-small",
        &inserted.id,
    )
    .await
    .unwrap();
    db.upsert_job(JobInput {
        id: "another-job".to_string(),
        account_id: None,
        kind: JobKind::ModelDownload,
        status: JobStatus::Pending,
        stage: JobStage::ModelDownloadStarting.as_str().to_string(),
        title: "Model download".to_string(),
        message: Some("Another queued model download".to_string()),
        current_count: 0,
        total_count: 100,
        failed_count: 0,
        payload_json: serde_json::json!({"model_id":"intfloat/multilingual-e5-small"}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    assert!(db
        .try_acquire_job_lock(
            "model_download:intfloat__multilingual-e5-small",
            "another-job",
        )
        .await
        .unwrap());
}

#[tokio::test]
async fn job_item_storage_round_trips_lifecycle() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_job(JobInput {
        id: "embedding-index:1:local-fastembed:intfloat__multilingual-e5-small".to_string(),
        account_id: Some(1),
        kind: JobKind::EmbeddingIndex,
        status: JobStatus::Running,
        stage: JobStage::EmbeddingPreparing.as_str().to_string(),
        title: "Vector index".to_string(),
        message: Some("Preparing vector index".to_string()),
        current_count: 0,
        total_count: 2,
        failed_count: 0,
        payload_json: serde_json::json!({
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-small"
        }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    for repo_id in [7, 8] {
        db.upsert_job_item(JobItemInput {
            id: format!(
                "embedding-index:1:local-fastembed:intfloat__multilingual-e5-small:repo:{repo_id}"
            ),
            job_id: "embedding-index:1:local-fastembed:intfloat__multilingual-e5-small".to_string(),
            account_id: Some(1),
            kind: JobKind::EmbeddingIndex,
            target_type: "repository".to_string(),
            target_id: repo_id.to_string(),
            target_label: Some(format!("octo/repo-{repo_id}")),
            status: JobStatus::Pending,
            stage: JobStage::EmbeddingPreparing.as_str().to_string(),
            payload_json: serde_json::json!({ "repository_id": repo_id }),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    }

    let counts = db
        .job_item_counts("embedding-index:1:local-fastembed:intfloat__multilingual-e5-small")
        .await
        .unwrap();
    assert_eq!(counts.total_count, 2);
    assert_eq!(counts.pending_count, 2);

    let claimed = db
        .claim_next_job_item("embedding-index:1:local-fastembed:intfloat__multilingual-e5-small")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claimed.status, JobStatus::Running);
    assert_eq!(claimed.target_type, "repository");

    db.update_job_item(JobItemUpdateInput {
        id: claimed.id.clone(),
        status: JobStatus::Succeeded,
        stage: JobStage::EmbeddingReady.as_str().to_string(),
        result_json: Some(serde_json::json!({ "vector_doc_id": "doc-1" })),
        error_message: None,
    })
    .await
    .unwrap();

    let items = db
        .job_items_for_job("embedding-index:1:local-fastembed:intfloat__multilingual-e5-small")
        .await
        .unwrap();
    assert_eq!(items.len(), 2);
    assert!(items.iter().any(|item| item.status == JobStatus::Succeeded));
    assert!(items.iter().any(|item| item.status == JobStatus::Pending));

    let counts = db
        .job_item_counts("embedding-index:1:local-fastembed:intfloat__multilingual-e5-small")
        .await
        .unwrap();
    assert_eq!(counts.succeeded_count, 1);
    assert_eq!(counts.pending_count, 1);
}

#[tokio::test]
async fn recover_interrupted_job_items_moves_running_items_back_to_pending() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_job(JobInput {
        id: "embedding-index:1:local-fastembed:intfloat__multilingual-e5-small".to_string(),
        account_id: Some(1),
        kind: JobKind::EmbeddingIndex,
        status: JobStatus::Running,
        stage: JobStage::EmbeddingGenerating.as_str().to_string(),
        title: "Vector index".to_string(),
        message: Some("Generating embeddings".to_string()),
        current_count: 0,
        total_count: 1,
        failed_count: 0,
        payload_json: serde_json::json!({
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-small"
        }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: "embedding-index:1:local-fastembed:intfloat__multilingual-e5-small:repo:7".to_string(),
        job_id: "embedding-index:1:local-fastembed:intfloat__multilingual-e5-small".to_string(),
        account_id: Some(1),
        kind: JobKind::EmbeddingIndex,
        target_type: "repository".to_string(),
        target_id: "7".to_string(),
        target_label: Some("octo/repo".to_string()),
        status: JobStatus::Running,
        stage: JobStage::EmbeddingGenerating.as_str().to_string(),
        payload_json: serde_json::json!({ "repository_id": 7 }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    let recovered = db
        .recover_interrupted_job_items(JobKind::EmbeddingIndex)
        .await
        .unwrap();

    assert_eq!(recovered, 1);
    let claimed = db
        .claim_next_job_item("embedding-index:1:local-fastembed:intfloat__multilingual-e5-small")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claimed.status, JobStatus::Running);
    assert_eq!(claimed.target_id, "7");
}
