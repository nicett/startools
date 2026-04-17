use startools_lib::commands::{DashboardPayload, SettingsPayload};

#[test]
fn dashboard_payload_serializes_for_frontend() {
    let payload = DashboardPayload {
        collections_count: 2,
        repositories_count: 10,
        failed_tasks_count: 1,
        total_tokens: 1500,
        estimated_cost_usd: 0.006,
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["collections_count"], 2);
    assert_eq!(json["estimated_cost_usd"], 0.006);
}

#[test]
fn settings_payload_exposes_local_credential_notice() {
    let payload = SettingsPayload::empty();
    assert!(payload.local_credentials_notice.contains("stored locally"));
}
