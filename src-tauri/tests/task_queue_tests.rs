use serde_json::json;
use startools_lib::domain::{TaskKind, TaskStatus};
use startools_lib::storage::{Db, NewTask};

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

    db.mark_task_failed(task.id, "provider timeout").await.unwrap();

    let stored = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(stored.status, TaskStatus::Failed);
    assert_eq!(stored.retry_count, 1);
    assert_eq!(stored.last_error.as_deref(), Some("provider timeout"));
}
