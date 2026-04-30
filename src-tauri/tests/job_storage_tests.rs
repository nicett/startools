use startools_lib::storage::{
    Db, JobCenterFilter, JobInput, JobKind, JobStage, JobStatus, JobUpdateInput,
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
