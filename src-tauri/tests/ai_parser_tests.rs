use startools_lib::{
    ai::{parse_repo_analysis, RepoAnalysisInput, RigChatConfig},
    error::AppError,
};

#[test]
fn repo_analysis_json_parses_required_fields() {
    let json = r#"{
      "summary": "Tauri builds small desktop apps with web frontends.",
      "domains": ["desktop", "rust"],
      "tech_stack": ["Rust", "WebView"],
      "use_cases": ["desktop apps"],
      "maturity": "mature",
      "maintenance_status": "active",
      "learning_value": "high",
      "quality_score": 92,
      "activity_score": 88,
      "risk_level": "low",
      "risk_notes": ["API changes require migration attention"],
      "adoption_suggestion": "Use for Rust-first desktop applications.",
      "alternatives_or_related": ["Electron", "Neutralino"],
      "recommended_for": ["Rust desktop apps"],
      "not_recommended_for": ["Teams avoiding Rust"]
    }"#;

    let parsed = parse_repo_analysis(json).unwrap();
    assert_eq!(parsed.quality_score, 92);
    assert_eq!(parsed.domains, vec!["desktop", "rust"]);
}

#[test]
fn prompt_marks_missing_context_explicitly() {
    let input = RepoAnalysisInput {
        owner: "owner".to_string(),
        name: "repo".to_string(),
        description: None,
        topics: vec![],
        primary_language: None,
        stars: 10,
        forks: 1,
        license: None,
        readme_summary: None,
        activity_summary: None,
    };

    let prompt = input.to_prompt();
    assert!(prompt.contains("description: MISSING"));
    assert!(prompt.contains("readme_summary: MISSING"));
}

#[test]
fn prompt_marks_empty_optional_context_as_missing() {
    let input = RepoAnalysisInput {
        owner: "owner".to_string(),
        name: "repo".to_string(),
        description: Some("".to_string()),
        topics: vec![],
        primary_language: Some("   ".to_string()),
        stars: 10,
        forks: 1,
        license: Some("\t".to_string()),
        readme_summary: Some("\n  ".to_string()),
        activity_summary: Some("  \r\n".to_string()),
    };

    let prompt = input.to_prompt();
    assert!(prompt.contains("description: MISSING"));
    assert!(prompt.contains("primary_language: MISSING"));
    assert!(prompt.contains("license: MISSING"));
    assert!(prompt.contains("readme_summary: MISSING"));
    assert!(prompt.contains("activity_summary: MISSING"));
}

#[test]
fn prompt_marks_empty_topics_as_missing() {
    let input = RepoAnalysisInput {
        owner: "owner".to_string(),
        name: "repo".to_string(),
        description: None,
        topics: vec!["".to_string(), "   ".to_string(), "\t".to_string()],
        primary_language: None,
        stars: 10,
        forks: 1,
        license: None,
        readme_summary: None,
        activity_summary: None,
    };

    let prompt = input.to_prompt();
    assert!(prompt.contains("topics: MISSING"));
}

#[test]
fn repo_analysis_malformed_json_returns_ai_error() {
    let err = parse_repo_analysis("not-json").unwrap_err();

    assert!(matches!(err, AppError::Ai(_)));
    assert!(err
        .to_string()
        .contains("invalid repository analysis JSON"));
}

#[test]
fn rig_chat_config_debug_redacts_api_key() {
    let config = RigChatConfig {
        provider: "openai-compatible".to_string(),
        base_url: Some("https://example.test/v1".to_string()),
        api_key: "secret-key-123".to_string(),
        model: "model-name".to_string(),
    };

    let debug = format!("{config:?}");
    assert!(!debug.contains("secret-key-123"));
    assert!(debug.contains("<redacted>"));
}

#[test]
fn rig_chat_config_validates_required_fields() {
    let config = RigChatConfig {
        provider: "openai-compatible".to_string(),
        base_url: None,
        api_key: "secret-key-123".to_string(),
        model: "model-name".to_string(),
    };

    config.validate().unwrap();
}

#[test]
fn rig_chat_config_rejects_empty_provider() {
    let config = RigChatConfig {
        provider: "   ".to_string(),
        base_url: None,
        api_key: "secret-key-123".to_string(),
        model: "model-name".to_string(),
    };

    let err = config.validate().unwrap_err();
    assert!(matches!(err, AppError::Config(_)));
    assert!(err.to_string().contains("chat provider is required"));
}

#[test]
fn rig_chat_config_rejects_empty_api_key() {
    let config = RigChatConfig {
        provider: "openai-compatible".to_string(),
        base_url: None,
        api_key: "\t".to_string(),
        model: "model-name".to_string(),
    };

    let err = config.validate().unwrap_err();
    assert!(matches!(err, AppError::Config(_)));
    assert!(err.to_string().contains("chat api key is required"));
}

#[test]
fn rig_chat_config_rejects_empty_model() {
    let config = RigChatConfig {
        provider: "openai-compatible".to_string(),
        base_url: None,
        api_key: "secret-key-123".to_string(),
        model: "\n  ".to_string(),
    };

    let err = config.validate().unwrap_err();
    assert!(matches!(err, AppError::Config(_)));
    assert!(err.to_string().contains("chat model is required"));
}
