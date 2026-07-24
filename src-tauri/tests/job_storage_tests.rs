use startools_lib::storage::{
    Db, JobCenterFilter, JobEventInput, JobInput, JobItemInput, JobItemUpdateInput, JobKind,
    JobStage, JobStatus, JobUpdateInput,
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

    assert_job_items_attempt_count_column(db.pool()).await;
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

    assert_job_items_attempt_count_column(db.pool()).await;
}

async fn assert_job_items_attempt_count_column(pool: &sqlx::SqlitePool) {
    let columns = sqlx::query_as::<_, (i64, String, String, i64, Option<String>, i64)>(
        "PRAGMA table_info(job_items)",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let attempt_count = columns
        .iter()
        .find(|(_, name, _, _, _, _)| name == "attempt_count")
        .expect("job_items.attempt_count column should exist");

    assert_eq!(attempt_count.3, 1, "attempt_count should be NOT NULL");
    assert!(
        matches!(attempt_count.4.as_deref(), Some("0") | Some("'0'")),
        "attempt_count should default to 0, got {:?}",
        attempt_count.4
    );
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
async fn try_acquire_job_lock_replaces_expired_lock() {
    let db = Db::in_memory().await.unwrap();
    for job_id in ["job-a", "job-b"] {
        db.upsert_job(JobInput {
            id: job_id.to_string(),
            account_id: None,
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Pending,
            stage: "repository_analysis_queued".to_string(),
            title: "Repository analysis".to_string(),
            message: None,
            current_count: 0,
            total_count: 1,
            failed_count: 0,
            payload_json: serde_json::json!({}),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
    }

    assert!(db
        .try_acquire_job_lock("repository_analysis", "job-a")
        .await
        .unwrap());

    sqlx::query("UPDATE job_locks SET expires_at_ts = unixepoch() - 1 WHERE lock_key = ?1")
        .bind("repository_analysis")
        .execute(db.pool())
        .await
        .unwrap();

    assert!(db
        .try_acquire_job_lock("repository_analysis", "job-b")
        .await
        .unwrap());

    let lock_owner: String = sqlx::query_scalar("SELECT job_id FROM job_locks WHERE lock_key = ?1")
        .bind("repository_analysis")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(lock_owner, "job-b");
}

#[tokio::test]
async fn renew_job_lock_extends_only_the_owned_lock() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_job(JobInput {
        id: "job-a".to_string(),
        account_id: None,
        kind: JobKind::ModelDownload,
        status: JobStatus::Running,
        stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
        title: "Model download".to_string(),
        message: None,
        current_count: 0,
        total_count: 0,
        failed_count: 0,
        payload_json: serde_json::json!({}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    assert!(db
        .try_acquire_job_lock("model_download:test", "job-a")
        .await
        .unwrap());
    sqlx::query("UPDATE job_locks SET expires_at_ts = unixepoch() + 1 WHERE lock_key = ?1")
        .bind("model_download:test")
        .execute(db.pool())
        .await
        .unwrap();

    assert!(!db
        .renew_job_lock("model_download:test", "another-job")
        .await
        .unwrap());
    assert!(db
        .renew_job_lock("model_download:test", "job-a")
        .await
        .unwrap());

    let remaining_seconds: i64 =
        sqlx::query_scalar("SELECT expires_at_ts - unixepoch() FROM job_locks WHERE lock_key = ?1")
            .bind("model_download:test")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert!(remaining_seconds > 60);
}

#[tokio::test]
async fn job_events_round_trip_in_created_order() {
    let db = Db::in_memory().await.unwrap();
    let job_id = "repository-analysis:1";
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Analyzing repositories".to_string()),
        current_count: 0,
        total_count: 2,
        failed_count: 0,
        payload_json: serde_json::json!({}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    db.insert_job_event(JobEventInput {
        job_id: job_id.to_string(),
        item_id: Some("repository-analysis:1:repo:41".to_string()),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        message: Some("Running LLM analysis for alpha/repo".to_string()),
        current_count: Some(0),
        total_count: Some(2),
        error_message: None,
    })
    .await
    .unwrap();
    db.insert_job_event(JobEventInput {
        job_id: job_id.to_string(),
        item_id: Some("repository-analysis:1:repo:41".to_string()),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Succeeded,
        stage: "analysis_ready".to_string(),
        message: Some("Analysis complete for alpha/repo".to_string()),
        current_count: Some(1),
        total_count: Some(2),
        error_message: None,
    })
    .await
    .unwrap();

    let events = db.job_events_for_job(job_id, 50).await.unwrap();

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].stage, "analysis_running_llm");
    assert_eq!(
        events[0].message.as_deref(),
        Some("Running LLM analysis for alpha/repo")
    );
    assert_eq!(events[1].stage, "analysis_ready");
    assert_eq!(events[1].status, JobStatus::Succeeded);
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

#[tokio::test]
async fn retry_failed_job_items_only_requeues_failed_items_and_recomputes_affected_parent_jobs() {
    let db = Db::in_memory().await.unwrap();
    let failed_job_id = "repository-analysis:1";
    let running_job_id = "repository-analysis:2";
    for (job_id, account_id, failed_count) in [(failed_job_id, 1, 1), (running_job_id, 2, 0)] {
        db.upsert_job(JobInput {
            id: job_id.to_string(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            status: JobStatus::Failed,
            stage: "analysis_failed".to_string(),
            title: "Repository analysis".to_string(),
            message: Some("Repository analysis failed".to_string()),
            current_count: 1,
            total_count: 3,
            failed_count,
            payload_json: serde_json::json!({}),
            result_json: None,
            error_message: Some("previous failure".to_string()),
        })
        .await
        .unwrap();
    }
    db.upsert_job_item(JobItemInput {
        id: format!("{failed_job_id}:repo:1"),
        job_id: failed_job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: "1".to_string(),
        target_label: Some("octo/failed".to_string()),
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        payload_json: serde_json::json!({"repository_id":1}),
        result_json: None,
        error_message: Some("llm failed".to_string()),
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{failed_job_id}:repo:2"),
        job_id: failed_job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: "2".to_string(),
        target_label: Some("octo/running".to_string()),
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        payload_json: serde_json::json!({"repository_id":2}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{failed_job_id}:repo:3"),
        job_id: failed_job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: "3".to_string(),
        target_label: Some("octo/done".to_string()),
        status: JobStatus::Succeeded,
        stage: "analysis_ready".to_string(),
        payload_json: serde_json::json!({"repository_id":3}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    let affected = db
        .retry_failed_job_items(
            JobKind::RepositoryAnalysis,
            "analysis_pending",
            "analysis_running_llm",
            "Retrying repository analysis",
        )
        .await
        .unwrap();

    assert_eq!(affected, 1);
    let items = db.job_items_for_job(failed_job_id).await.unwrap();
    let retried = items.iter().find(|item| item.target_id == "1").unwrap();
    assert_eq!(retried.status, JobStatus::Pending);
    assert_eq!(retried.stage, "analysis_pending");
    assert_eq!(retried.error_message, None);
    assert_eq!(
        items
            .iter()
            .find(|item| item.target_id == "2")
            .unwrap()
            .status,
        JobStatus::Running
    );
    assert_eq!(
        items
            .iter()
            .find(|item| item.target_id == "3")
            .unwrap()
            .status,
        JobStatus::Succeeded
    );

    let job = db.job_by_id(failed_job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Running);
    assert_eq!(job.current_count, 1);
    assert_eq!(job.total_count, 3);
    assert_eq!(job.failed_count, 0);
    let unaffected = db.job_by_id(running_job_id).await.unwrap().unwrap();
    assert_eq!(unaffected.status, JobStatus::Failed);
    assert_eq!(
        unaffected.error_message.as_deref(),
        Some("previous failure")
    );
}

#[tokio::test]
async fn retry_failed_job_items_by_id_requeues_only_selected_failed_items() {
    let db = Db::in_memory().await.unwrap();
    let job_id = "repository-analysis:1";
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(1),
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
    for id in ["selected", "unselected"] {
        db.upsert_job_item(JobItemInput {
            id: format!("{job_id}:{id}"),
            job_id: job_id.to_string(),
            account_id: Some(1),
            kind: JobKind::RepositoryAnalysis,
            target_type: "repository".to_string(),
            target_id: id.to_string(),
            target_label: Some(format!("owner/{id}")),
            status: JobStatus::Failed,
            stage: "analysis_failed".to_string(),
            payload_json: serde_json::json!({ "repository_id": id }),
            result_json: None,
            error_message: Some("llm failed".to_string()),
        })
        .await
        .unwrap();
    }

    let affected = db
        .retry_failed_job_items_by_ids(
            Some(1),
            &[JobKind::RepositoryAnalysis],
            &[format!("{job_id}:selected")],
        )
        .await
        .unwrap();

    assert_eq!(affected, 1);
    let items = db.job_items_for_job(job_id).await.unwrap();
    let selected = items
        .iter()
        .find(|item| item.target_id == "selected")
        .unwrap();
    let unselected = items
        .iter()
        .find(|item| item.target_id == "unselected")
        .unwrap();
    assert_eq!(selected.status, JobStatus::Pending);
    assert_eq!(selected.stage, "analysis_pending");
    assert_eq!(selected.error_message, None);
    assert_eq!(unselected.status, JobStatus::Failed);

    let job = db.job_by_id(job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Running);
    assert_eq!(job.stage, "analysis_waiting");
    assert_eq!(job.failed_count, 1);
    assert_eq!(job.current_count, 0);
    assert_eq!(job.total_count, 2);
}

#[tokio::test]
async fn job_item_attempt_count_increments_on_each_claim_and_survives_retry() {
    let db = Db::in_memory().await.unwrap();
    let job_id = "repository-analysis:1";
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_pending".to_string(),
        title: "Repository analysis".to_string(),
        message: None,
        current_count: 0,
        total_count: 1,
        failed_count: 0,
        payload_json: serde_json::json!({}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{job_id}:repo:1"),
        job_id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: "1".to_string(),
        target_label: Some("owner/repo".to_string()),
        status: JobStatus::Pending,
        stage: "analysis_pending".to_string(),
        payload_json: serde_json::json!({ "repository_id": 1 }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    let claimed = db.claim_next_job_item(job_id).await.unwrap().unwrap();
    assert_eq!(claimed.attempt_count, 1);
    db.update_job_item(JobItemUpdateInput {
        id: claimed.id.clone(),
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        result_json: None,
        error_message: Some("llm failed".to_string()),
    })
    .await
    .unwrap();
    db.retry_failed_job_items(
        JobKind::RepositoryAnalysis,
        "analysis_pending",
        "analysis_waiting",
        "Repository analysis requeued.",
    )
    .await
    .unwrap();

    let claimed_again = db.claim_next_job_item(job_id).await.unwrap().unwrap();
    assert_eq!(claimed_again.attempt_count, 2);
}
