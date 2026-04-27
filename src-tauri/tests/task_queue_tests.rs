use serde_json::json;
use startools_lib::domain::{TaskKind, TaskStatus};
use startools_lib::storage::{Db, NewTask};
use tokio::sync::Barrier;
use uuid::Uuid;

#[tokio::test]
async fn pending_task_can_be_claimed_and_completed() {
    let db = Db::in_memory().await.unwrap();
    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({"repository_id": 7}),
        })
        .await
        .unwrap();

    let task = db.claim_next_task().await.unwrap().unwrap();
    assert_eq!(task.id, task_id);
    assert_eq!(task.status, TaskStatus::Running);

    db.mark_task_succeeded(task.id).await.unwrap();
    let stored = db.get_task(task.id).await.unwrap().unwrap();
    assert_eq!(stored.status, TaskStatus::Succeeded);
}

#[tokio::test]
async fn startup_recovers_running_tasks_to_pending() {
    let db = Db::in_memory().await.unwrap();
    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::SyncStars,
            payload: json!({}),
        })
        .await
        .unwrap();
    let claimed = db.claim_next_task().await.unwrap().unwrap();
    assert_eq!(claimed.id, task_id);

    let recovered = db.recover_interrupted_tasks().await.unwrap();
    assert_eq!(recovered, 1);

    let stored = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(stored.status, TaskStatus::Pending);
}

#[tokio::test]
async fn failed_task_records_error_and_retry_count() {
    let db = Db::in_memory().await.unwrap();
    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::EmbedReadmeSummary,
            payload: json!({"repository_id": 9}),
        })
        .await
        .unwrap();
    let task = db.claim_next_task().await.unwrap().unwrap();

    db.mark_task_failed(task.id, "provider timeout")
        .await
        .unwrap();

    let stored = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(stored.status, TaskStatus::Failed);
    assert_eq!(stored.retry_count, 1);
    assert_eq!(stored.last_error.as_deref(), Some("provider timeout"));
}

#[tokio::test]
async fn claim_next_task_returns_none_when_queue_is_empty() {
    let db = Db::in_memory().await.unwrap();

    let task = db.claim_next_task().await.unwrap();

    assert!(task.is_none());
}

#[tokio::test]
async fn claim_next_task_returns_oldest_pending_task_first() {
    let db = Db::in_memory().await.unwrap();
    let first_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::SyncStars,
            payload: json!({"repository_id": 1}),
        })
        .await
        .unwrap();
    let second_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({"repository_id": 2}),
        })
        .await
        .unwrap();

    let first = db.claim_next_task().await.unwrap().unwrap();
    let second = db.claim_next_task().await.unwrap().unwrap();

    assert_eq!(first.id, first_id);
    assert_eq!(second.id, second_id);
}

#[tokio::test]
async fn claim_next_task_of_kinds_skips_pending_tasks_the_worker_cannot_handle() {
    let db = Db::in_memory().await.unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::SyncStars,
        payload: json!({"source": "manual"}),
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({"repository_id": 42}),
    })
    .await
    .unwrap();

    let task = db
        .claim_next_task_of_kinds(&[TaskKind::AnalyzeRepo, TaskKind::BuildRepoVectorIndex])
        .await
        .unwrap()
        .unwrap();

    assert_eq!(task.kind, TaskKind::AnalyzeRepo);
    assert_eq!(task.payload["repository_id"], 42);
}

#[tokio::test]
async fn task_payload_round_trips_through_storage() {
    let db = Db::in_memory().await.unwrap();
    let payload = json!({
        "repository_id": 9,
        "nested": {"value": [1, 2, 3]},
        "flags": ["a", "b"]
    });
    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::EmbedReadmeSummary,
            payload: payload.clone(),
        })
        .await
        .unwrap();

    let stored = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(stored.payload, payload);
}

#[tokio::test]
async fn concurrent_claimers_claim_different_tasks() {
    let path = std::env::temp_dir().join(format!("startools-task-queue-{}.db", Uuid::new_v4()));
    let db = Db::connect(&path).await.unwrap();
    let first_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::SyncStars,
            payload: json!({"repository_id": 1}),
        })
        .await
        .unwrap();
    let second_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({"repository_id": 2}),
        })
        .await
        .unwrap();
    let barrier = std::sync::Arc::new(Barrier::new(3));
    let first_db = db.clone();
    let second_db = db.clone();
    let first_barrier = barrier.clone();
    let second_barrier = barrier.clone();

    let first = tokio::spawn(async move {
        first_barrier.wait().await;
        first_db.claim_next_task().await.unwrap().unwrap()
    });
    let second = tokio::spawn(async move {
        second_barrier.wait().await;
        second_db.claim_next_task().await.unwrap().unwrap()
    });

    barrier.wait().await;
    let first = first.await.unwrap();
    let second = second.await.unwrap();

    let mut ids = vec![first.id, second.id];
    ids.sort_unstable();
    assert_eq!(ids, vec![first_id, second_id]);
    assert_ne!(first.id, second.id);
}

#[tokio::test]
async fn marking_pending_task_as_complete_returns_error() {
    let db = Db::in_memory().await.unwrap();
    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::GenerateCollections,
            payload: json!({}),
        })
        .await
        .unwrap();

    let err = db.mark_task_succeeded(task_id).await.unwrap_err();
    assert!(err.to_string().contains("status = 'running'"));

    let err = db
        .mark_task_failed(task_id, "provider timeout")
        .await
        .unwrap_err();
    assert!(err.to_string().contains("status = 'running'"));
}

#[tokio::test]
async fn marking_missing_task_as_complete_returns_error() {
    let db = Db::in_memory().await.unwrap();

    let success_err = db.mark_task_succeeded(999_999).await.unwrap_err();
    assert!(success_err.to_string().contains("status = 'running'"));

    let failure_err = db
        .mark_task_failed(999_999, "provider timeout")
        .await
        .unwrap_err();
    assert!(failure_err.to_string().contains("status = 'running'"));
}
