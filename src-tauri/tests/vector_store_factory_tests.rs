use startools_lib::search::vector_store_factory::build_vector_store_from_settings;
use startools_lib::storage::AppSettings;

#[tokio::test]
async fn local_fastembed_accepts_model_without_embedding_api_key() {
    let settings = AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    let vector_store = build_vector_store_from_settings(Some(&settings), "sqlite:///tmp/vector.db")
        .await
        .expect("factory should accept local-fastembed without an api key");

    assert!(vector_store.is_some());
}

#[tokio::test]
async fn unsupported_local_fastembed_model_returns_none() {
    let settings = AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("not-a-real-model".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    let vector_store = build_vector_store_from_settings(Some(&settings), "sqlite:///tmp/vector.db")
        .await
        .expect("factory should ignore unsupported local-fastembed models");

    assert!(vector_store.is_none());
}

#[tokio::test]
async fn openai_compatible_still_requires_embedding_api_key() {
    let settings = AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: None,
        embedding_model: Some("text-embedding-3-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    let vector_store = build_vector_store_from_settings(Some(&settings), "sqlite:///tmp/vector.db")
        .await
        .expect("factory should handle openai-compatible settings");

    assert!(vector_store.is_none());
}
