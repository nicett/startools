use startools_lib::domain::{TaskKind, TaskStatus, UsageRecord};

#[test]
fn task_kind_serializes_as_snake_case() {
    let value = serde_json::to_value(TaskKind::AnalyzeRepo).unwrap();
    assert_eq!(value, "analyze_repo");
}

#[test]
fn task_status_recovers_running_as_pending() {
    assert_eq!(TaskStatus::Running.recovered_after_startup(), TaskStatus::Pending);
    assert_eq!(TaskStatus::Paused.recovered_after_startup(), TaskStatus::Paused);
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
