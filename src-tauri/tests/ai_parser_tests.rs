use rig::completion::AssistantContent;
use rig::OneOrMany;
use startools_lib::{
    ai::{
        assistant_text, map_anthropic_usage, map_openai_usage, ollama_native_chat_url,
        parse_repo_analysis, rig_chat_config_from_settings, RepoAnalysisInput, RigChatConfig,
    },
    error::AppError,
    storage::AppSettings,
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
fn repo_analysis_json_normalizes_ten_point_float_scores() {
    let json = r#"{
      "summary": "A React UI component library.",
      "domains": ["frontend", "ui"],
      "tech_stack": ["React", "TypeScript"],
      "use_cases": ["design systems"],
      "maturity": "mature",
      "maintenance_status": "active",
      "learning_value": "high",
      "quality_score": 9.5,
      "activity_score": "8.2",
      "risk_level": "low",
      "risk_notes": ["Watch API changes"],
      "adoption_suggestion": "Use for React apps.",
      "alternatives_or_related": ["Radix UI"],
      "recommended_for": ["Frontend teams"],
      "not_recommended_for": ["Non-React projects"]
    }"#;

    let parsed = parse_repo_analysis(json).unwrap();
    assert_eq!(parsed.quality_score, 95);
    assert_eq!(parsed.activity_score, 82);
}

#[test]
fn repo_analysis_json_accepts_string_for_list_fields() {
    let json = r#"{
      "summary": "A React UI component library.",
      "domains": "frontend",
      "tech_stack": "React",
      "use_cases": "Build interfaces",
      "maturity": "mature",
      "maintenance_status": "active",
      "learning_value": "high",
      "quality_score": 95,
      "activity_score": 88,
      "risk_level": "low",
      "risk_notes": "Requires manual updates.",
      "adoption_suggestion": "Use for React apps.",
      "alternatives_or_related": "Radix UI",
      "recommended_for": "Frontend teams",
      "not_recommended_for": ""
    }"#;

    let parsed = parse_repo_analysis(json).unwrap();
    assert_eq!(parsed.domains, vec!["frontend"]);
    assert_eq!(parsed.tech_stack, vec!["React"]);
    assert_eq!(parsed.risk_notes, vec!["Requires manual updates."]);
    assert!(parsed.not_recommended_for.is_empty());
}

#[test]
fn repo_analysis_json_coerces_numeric_scalars_and_list_items_to_strings() {
    let json = r#"{
      "summary": "A repository with noisy AI output.",
      "domains": [85, "frontend"],
      "tech_stack": true,
      "use_cases": ["Build interfaces", 90],
      "maturity": 80,
      "maintenance_status": false,
      "learning_value": 75,
      "quality_score": 95,
      "activity_score": 88,
      "risk_level": 20,
      "risk_notes": [82, "Needs verification"],
      "adoption_suggestion": 70,
      "alternatives_or_related": ["Radix UI", 64],
      "recommended_for": 91,
      "not_recommended_for": null
    }"#;

    let parsed = parse_repo_analysis(json).unwrap();
    assert_eq!(parsed.domains, vec!["85", "frontend"]);
    assert_eq!(parsed.tech_stack, vec!["true"]);
    assert_eq!(parsed.use_cases, vec!["Build interfaces", "90"]);
    assert_eq!(parsed.maturity, "80");
    assert_eq!(parsed.maintenance_status, "false");
    assert_eq!(parsed.learning_value, "75");
    assert_eq!(parsed.risk_level, "20");
    assert_eq!(parsed.risk_notes, vec!["82", "Needs verification"]);
    assert_eq!(parsed.adoption_suggestion, "70");
    assert_eq!(parsed.alternatives_or_related, vec!["Radix UI", "64"]);
    assert_eq!(parsed.recommended_for, vec!["91"]);
    assert!(parsed.not_recommended_for.is_empty());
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
    assert!(err.to_string().contains("invalid repository analysis JSON"));
}

#[test]
fn rig_chat_config_debug_redacts_api_key() {
    let config = RigChatConfig {
        provider: "openai-compatible".to_string(),
        base_url: Some("https://example.test/v1".to_string()),
        api_key: "secret-key-123".to_string(),
        model: "model-name".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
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
        input_price_per_million: None,
        output_price_per_million: None,
    };

    config.validate().unwrap();
}

#[test]
fn rig_chat_config_accepts_supported_providers() {
    for provider in ["openai", "openai-compatible", "anthropic", "ollama"] {
        RigChatConfig {
            provider: provider.to_string(),
            base_url: None,
            api_key: "secret-key-123".to_string(),
            model: "model-name".to_string(),
            input_price_per_million: None,
            output_price_per_million: None,
        }
        .validate()
        .unwrap();
    }
}

#[test]
fn rig_chat_config_rejects_unsupported_provider() {
    let config = RigChatConfig {
        provider: "unknown".to_string(),
        base_url: None,
        api_key: "secret-key-123".to_string(),
        model: "model-name".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    let err = config.validate().unwrap_err();
    assert!(matches!(err, AppError::Config(_)));
    assert!(err.to_string().contains("unsupported chat provider"));
    assert!(!err.to_string().contains("secret-key-123"));
}

#[test]
fn rig_chat_config_rejects_empty_provider() {
    let config = RigChatConfig {
        provider: "   ".to_string(),
        base_url: None,
        api_key: "secret-key-123".to_string(),
        model: "model-name".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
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
        input_price_per_million: None,
        output_price_per_million: None,
    };

    let err = config.validate().unwrap_err();
    assert!(matches!(err, AppError::Config(_)));
    assert!(err.to_string().contains("chat api key is required"));
}

#[test]
fn rig_chat_config_allows_empty_api_key_for_ollama() {
    let config = RigChatConfig {
        provider: "ollama".to_string(),
        base_url: Some("http://localhost:11434".to_string()),
        api_key: "  ".to_string(),
        model: "qwen3.6:27b".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    config.validate().unwrap();
}

#[test]
fn rig_chat_config_rejects_empty_model() {
    let config = RigChatConfig {
        provider: "openai-compatible".to_string(),
        base_url: None,
        api_key: "secret-key-123".to_string(),
        model: "\n  ".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    let err = config.validate().unwrap_err();
    assert!(matches!(err, AppError::Config(_)));
    assert!(err.to_string().contains("chat model is required"));
}

#[test]
fn rig_chat_config_from_settings_normalizes_values() {
    let config = rig_chat_config_from_settings(&AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some(" openai-compatible ".to_string()),
        chat_base_url: Some(" https://api.example.test/v1 ".to_string()),
        chat_api_key: Some(" secret-key-123 ".to_string()),
        chat_model: Some(" gpt-4.1-mini ".to_string()),
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: Some(0.15),
        output_price_per_million: Some(0.60),
    })
    .unwrap();

    assert_eq!(config.provider, "openai-compatible");
    assert_eq!(
        config.base_url.as_deref(),
        Some("https://api.example.test/v1")
    );
    assert_eq!(config.api_key, "secret-key-123");
    assert_eq!(config.model, "gpt-4.1-mini");
    assert_eq!(config.input_price_per_million, Some(0.15));
    assert_eq!(config.output_price_per_million, Some(0.60));
}

#[test]
fn rig_chat_config_from_settings_rejects_missing_required_fields() {
    let err = rig_chat_config_from_settings(&AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("  ".to_string()),
        chat_model: Some("gpt-4.1-mini".to_string()),
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .unwrap_err();

    assert!(matches!(err, AppError::Config(_)));
    assert!(err.to_string().contains("chat api key is required"));
}

#[test]
fn ollama_native_chat_url_maps_explicit_ollama_base_url() {
    let config = RigChatConfig {
        provider: "ollama".to_string(),
        base_url: Some("http://192.168.1.167:11434".to_string()),
        api_key: "ollama".to_string(),
        model: "qwen3.6:27b".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    assert_eq!(
        ollama_native_chat_url(&config).as_deref(),
        Some("http://192.168.1.167:11434/api/chat")
    );
}

#[test]
fn ollama_native_chat_url_normalizes_explicit_ollama_v1_base_url() {
    let config = RigChatConfig {
        provider: "ollama".to_string(),
        base_url: Some("http://192.168.1.167:11434/v1".to_string()),
        api_key: "ollama".to_string(),
        model: "qwen3.6:27b".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    assert_eq!(
        ollama_native_chat_url(&config).as_deref(),
        Some("http://192.168.1.167:11434/api/chat")
    );
}

#[test]
fn ollama_native_chat_url_uses_localhost_default_when_base_url_is_missing() {
    let config = RigChatConfig {
        provider: "ollama".to_string(),
        base_url: None,
        api_key: "ollama".to_string(),
        model: "qwen3.6:27b".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    assert_eq!(
        ollama_native_chat_url(&config).as_deref(),
        Some("http://localhost:11434/api/chat")
    );
}

#[test]
fn ollama_native_chat_url_ignores_openai_compatible_settings() {
    let config = RigChatConfig {
        provider: "openai-compatible".to_string(),
        base_url: Some("http://127.0.0.1:11434/v1".to_string()),
        api_key: "secret-key-123".to_string(),
        model: "model-name".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    assert_eq!(ollama_native_chat_url(&config), None);
}

#[test]
fn openai_usage_mapping_derives_output_tokens() {
    let usage = map_openai_usage(100, 175, Some(1.0), Some(3.0));

    assert_eq!(usage.input_tokens, Some(100));
    assert_eq!(usage.output_tokens, Some(75));
    assert_eq!(usage.total_tokens, Some(175));
    assert_eq!(usage.input_price_per_million, Some(1.0));
    assert_eq!(usage.output_price_per_million, Some(3.0));
}

#[test]
fn anthropic_usage_mapping_includes_cache_tokens() {
    let usage = map_anthropic_usage(100, Some(20), Some(5), 50, Some(1.0), Some(3.0));

    assert_eq!(usage.input_tokens, Some(125));
    assert_eq!(usage.output_tokens, Some(50));
    assert_eq!(usage.total_tokens, Some(175));
}

#[test]
fn assistant_text_concatenates_text_blocks() {
    let choice = OneOrMany::many(vec![
        AssistantContent::text("{\"summary\":\"one\""),
        AssistantContent::text("}"),
    ])
    .unwrap();

    assert_eq!(assistant_text(choice).unwrap(), "{\"summary\":\"one\"}");
}
