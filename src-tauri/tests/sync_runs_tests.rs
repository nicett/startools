use serde_json::json;
use startools_lib::storage::{
    Db, NewSyncRun, NewSyncRunChange, SyncChangeKind, SyncRunStage, SyncTriggerSource,
};

#[tokio::test]
async fn sync_run_lifecycle_records_summary_and_changes() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let run_id = db
        .create_sync_run(NewSyncRun {
            account_id,
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();

    db.update_sync_run_progress(run_id, SyncRunStage::FetchingStars, 2, 150, 140, 0, 0, 0)
        .await
        .unwrap();

    db.insert_sync_run_change(NewSyncRunChange {
        sync_run_id: run_id,
        repository_id: Some(42),
        github_id: 101,
        repository_full_name: "tauri-apps/tauri".to_string(),
        change_kind: SyncChangeKind::StarredAdded,
        change_summary: "Newly starred repository".to_string(),
        before_json: None,
        after_json: Some(json!({ "full_name": "tauri-apps/tauri" })),
    })
    .await
    .unwrap();

    db.finish_sync_run_success(run_id, 2, 150, 140, 1, 0, 12)
        .await
        .unwrap();

    let payload = db.sync_center_snapshot().await.unwrap();
    assert_eq!(payload.current, None);
    assert_eq!(payload.latest.as_ref().unwrap().status, "succeeded");
    assert_eq!(payload.latest.as_ref().unwrap().starred_added, 1);
    assert!(payload.latest.as_ref().unwrap().started_at_ts.is_positive());
    assert!(payload
        .latest
        .as_ref()
        .unwrap()
        .finished_at_ts
        .is_some_and(|value| value > 0));
    assert_eq!(payload.history.len(), 1);
    assert_eq!(payload.history[0].changes.len(), 1);
    assert_eq!(payload.history[0].changes[0].change_kind, "starred_added");
}

#[tokio::test]
async fn finish_sync_run_failed_persists_failure_metadata() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let run_id = db
        .create_sync_run(NewSyncRun {
            account_id,
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();

    db.finish_sync_run_failed(run_id, "sync exploded")
        .await
        .unwrap();

    let row: (String, String, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT status, stage, error_message, finished_at FROM sync_runs WHERE id = ?1",
    )
    .bind(run_id)
    .fetch_one(db.pool())
    .await
    .unwrap();

    assert_eq!(row.0, "failed");
    assert_eq!(row.1, "failed");
    assert_eq!(row.2.as_deref(), Some("sync exploded"));
    assert!(row.3.is_some());
}

#[tokio::test]
async fn update_nonexistent_sync_run_returns_error() {
    let db = Db::in_memory().await.unwrap();

    let err = db
        .update_sync_run_progress(999, SyncRunStage::FetchingStars, 1, 1, 1, 0, 0, 0)
        .await
        .unwrap_err();

    assert!(matches!(err, startools_lib::error::AppError::Storage(_)));
}

#[tokio::test]
async fn finishing_a_run_twice_returns_error() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let run_id = db
        .create_sync_run(NewSyncRun {
            account_id,
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();

    db.finish_sync_run_success(run_id, 1, 1, 1, 0, 0, 0)
        .await
        .unwrap();

    let err = db
        .finish_sync_run_success(run_id, 2, 2, 2, 0, 0, 0)
        .await
        .unwrap_err();

    assert!(matches!(err, startools_lib::error::AppError::Storage(_)));
}

#[tokio::test]
async fn sync_run_retention_keeps_newest_100_and_never_deletes_running() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    for _ in 0..105 {
        let run_id = db
            .create_sync_run(NewSyncRun {
                account_id,
                trigger_source: SyncTriggerSource::Startup,
            })
            .await
            .unwrap();
        db.finish_sync_run_success(run_id, 1, 1, 1, 0, 0, 0)
            .await
            .unwrap();
    }
    let running_id = db
        .create_sync_run(NewSyncRun {
            account_id,
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();

    db.prune_sync_runs(100).await.unwrap();

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sync_runs")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(count.0, 101);

    let running: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM sync_runs WHERE id = ?1 AND status = 'running'")
            .bind(running_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(running.0, 1);
}

#[tokio::test]
async fn startup_recovery_marks_stale_running_sync_runs_interrupted() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let run_id = db
        .create_sync_run(NewSyncRun {
            account_id,
            trigger_source: SyncTriggerSource::Startup,
        })
        .await
        .unwrap();

    let recovered = db.recover_interrupted_sync_runs().await.unwrap();

    assert_eq!(recovered, 1);
    let row: (String,) = sqlx::query_as("SELECT status FROM sync_runs WHERE id = ?1")
        .bind(run_id)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(row.0, "interrupted");
}

#[tokio::test]
async fn create_sync_run_persists_account_id() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("alpha", "token-alpha").await.unwrap();

    let run_id = db
        .create_sync_run(NewSyncRun {
            account_id,
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();

    let stored_account_id: Option<i64> =
        sqlx::query_scalar("SELECT account_id FROM sync_runs WHERE id = ?1")
            .bind(run_id)
            .fetch_one(db.pool())
            .await
            .unwrap();

    assert_eq!(stored_account_id, Some(account_id));
}

#[tokio::test]
async fn sync_center_ignores_runs_from_other_accounts() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();

    let alpha_run = db
        .create_sync_run(NewSyncRun {
            account_id: alpha_id,
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();
    db.finish_sync_run_success(alpha_run, 1, 1, 1, 0, 0, 0)
        .await
        .unwrap();

    let beta_run = db
        .create_sync_run(NewSyncRun {
            account_id: beta_id,
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();
    db.finish_sync_run_success(beta_run, 1, 1, 1, 0, 0, 0)
        .await
        .unwrap();

    let payload = db.sync_center_snapshot_for_account(alpha_id).await.unwrap();

    assert!(payload.current.is_none());
    assert_eq!(payload.latest.as_ref().map(|run| run.id), Some(alpha_run));
    assert_eq!(payload.history.len(), 1);
    assert_eq!(payload.history[0].id, alpha_run);
}

#[tokio::test]
async fn sync_run_retention_keeps_recent_history_per_account() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();

    let mut alpha_runs = Vec::new();
    for _ in 0..3 {
        let run_id = db
            .create_sync_run(NewSyncRun {
                account_id: alpha_id,
                trigger_source: SyncTriggerSource::Manual,
            })
            .await
            .unwrap();
        db.finish_sync_run_success(run_id, 1, 1, 1, 0, 0, 0)
            .await
            .unwrap();
        alpha_runs.push(run_id);
    }

    let mut beta_runs = Vec::new();
    for _ in 0..3 {
        let run_id = db
            .create_sync_run(NewSyncRun {
                account_id: beta_id,
                trigger_source: SyncTriggerSource::Manual,
            })
            .await
            .unwrap();
        db.finish_sync_run_success(run_id, 1, 1, 1, 0, 0, 0)
            .await
            .unwrap();
        beta_runs.push(run_id);
    }

    db.prune_sync_runs(2).await.unwrap();

    let alpha_remaining: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM sync_runs WHERE account_id = ?1 ORDER BY id")
            .bind(alpha_id)
            .fetch_all(db.pool())
            .await
            .unwrap();
    let beta_remaining: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM sync_runs WHERE account_id = ?1 ORDER BY id")
            .bind(beta_id)
            .fetch_all(db.pool())
            .await
            .unwrap();

    assert_eq!(alpha_remaining, alpha_runs[1..].to_vec());
    assert_eq!(beta_remaining, beta_runs[1..].to_vec());
}
