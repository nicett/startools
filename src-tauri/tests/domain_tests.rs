use startools_lib::domain::{Account, TaskKind, TaskStatus, UsageRecord};
use startools_lib::error::{AppError, CommandError};

#[test]
fn task_kind_serializes_as_snake_case() {
    let value = serde_json::to_value(TaskKind::AnalyzeRepo).unwrap();
    assert_eq!(value, "analyze_repo");
}

#[test]
fn task_kind_serializes_build_repo_vector_index_as_snake_case() {
    let value = serde_json::to_value(TaskKind::BuildRepoVectorIndex).unwrap();
    assert_eq!(value, "build_repo_vector_index");
}

#[test]
fn task_status_recovers_running_as_pending() {
    assert_eq!(
        TaskStatus::Running.recovered_after_startup(),
        TaskStatus::Pending
    );
    assert_eq!(
        TaskStatus::Paused.recovered_after_startup(),
        TaskStatus::Paused
    );
}

#[test]
fn task_status_serializes_and_deserializes_running() {
    let serialized = serde_json::to_value(TaskStatus::Running).unwrap();
    assert_eq!(serialized, "running");

    let deserialized: TaskStatus = serde_json::from_value(serialized).unwrap();
    assert_eq!(deserialized, TaskStatus::Running);
}

#[test]
fn usage_record_calculates_estimated_cost() {
    let usage = UsageRecord {
        input_tokens: Some(1_000),
        output_tokens: Some(500),
        total_tokens: Some(1_500),
        input_price_per_million: Some(2.0),
        output_price_per_million: Some(8.0),
    };

    assert_eq!(usage.estimated_cost_usd(), Some(0.006));
}

#[test]
fn usage_record_returns_none_when_required_fields_are_missing() {
    let usage = UsageRecord {
        input_tokens: Some(1_000),
        output_tokens: None,
        total_tokens: Some(1_000),
        input_price_per_million: Some(2.0),
        output_price_per_million: Some(8.0),
    };

    assert_eq!(usage.estimated_cost_usd(), None);
}

#[test]
fn account_serialization_omits_github_token() {
    let account = Account {
        id: 7,
        github_login: "octocat".into(),
        github_token: "secret-token".into(),
    };

    let value = serde_json::to_value(&account).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "id": 7,
            "github_login": "octocat"
        })
    );
}

#[test]
fn account_debug_redacts_github_token() {
    let account = Account {
        id: 7,
        github_login: "octocat".into(),
        github_token: "secret-token".into(),
    };

    let debug = format!("{account:?}");
    assert!(debug.contains("<redacted>"));
    assert!(!debug.contains("secret-token"));
}

#[test]
fn command_error_preserves_machine_readable_kind() {
    let command_error: CommandError = AppError::GitHub("bad token".into()).into();

    assert_eq!(command_error.kind, "github");
    assert_eq!(command_error.message, "github error: bad token");
}
