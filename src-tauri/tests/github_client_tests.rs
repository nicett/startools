use startools_lib::github::{GitHubClient, GitHubRepository};

#[test]
fn starred_repository_json_maps_required_fields() {
    let json = r#"{
      "id": 1,
      "name": "tauri",
      "full_name": "tauri-apps/tauri",
      "owner": {"login": "tauri-apps"},
      "description": "Build smaller desktop apps",
      "language": "Rust",
      "stargazers_count": 90000,
      "forks_count": 2800,
      "watchers_count": 90000,
      "html_url": "https://github.com/tauri-apps/tauri",
      "topics": ["desktop", "rust"],
      "license": {"spdx_id": "MIT"},
      "created_at": "2020-01-01T00:00:00Z",
      "updated_at": "2026-01-01T00:00:00Z",
      "pushed_at": "2026-01-02T00:00:00Z"
    }"#;

    let repo: GitHubRepository = serde_json::from_str(json).unwrap();
    assert_eq!(repo.id, 1);
    assert_eq!(repo.owner.login, "tauri-apps");
    assert_eq!(repo.language.as_deref(), Some("Rust"));
    assert_eq!(repo.topics, vec!["desktop", "rust"]);
}

#[tokio::test]
async fn client_builds_authorized_request() {
    let client = GitHubClient::new("token-123".to_string());
    let request = client.starred_request(1).unwrap();
    assert_eq!(request.url().path(), "/user/starred");
    assert_eq!(request.url().query(), Some("per_page=100&page=1"));
    assert_eq!(
        request
            .headers()
            .get("authorization")
            .unwrap()
            .to_str()
            .unwrap(),
        "Bearer token-123"
    );
}
