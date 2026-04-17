use startools_lib::commands::{semantic_search_payloads, SearchResultPayload};

#[test]
fn search_result_payload_serializes_match_source() {
    let payload = SearchResultPayload {
        entity_type: "repository".to_string(),
        entity_id: 7,
        title: "tauri".to_string(),
        summary: "Rust desktop apps".to_string(),
        match_source: "repo_analysis_summary".to_string(),
        score: Some(0.92),
    };

    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["entity_type"], "repository");
    assert_eq!(json["entity_id"], 7);
    assert_eq!(json["title"], "tauri");
    assert_eq!(json["summary"], "Rust desktop apps");
    assert_eq!(json["match_source"], "repo_analysis_summary");
    assert!((json["score"].as_f64().unwrap() - 0.92).abs() < 1e-6);
}

#[tokio::test]
async fn semantic_search_helper_returns_empty_for_blank_query() {
    let results = semantic_search_payloads("   ").await.unwrap();

    assert!(results.is_empty());
}
