use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use startools_lib::{
    error::AppError,
    github::{GitHubClient, GitHubRepository},
};
use url::Url;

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
        request.headers().get("accept").unwrap().to_str().unwrap(),
        "application/vnd.github+json"
    );
    assert_eq!(
        request
            .headers()
            .get("user-agent")
            .unwrap()
            .to_str()
            .unwrap(),
        "startools"
    );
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

#[test]
fn client_preserves_base_url_path_without_trailing_slash() {
    let client = GitHubClient::with_base_url(
        "token-123".to_string(),
        Url::parse("https://example.test/api/v3").unwrap(),
    );

    let request = client.starred_request(2).unwrap();

    assert_eq!(request.url().path(), "/api/v3/user/starred");
    assert_eq!(request.url().query(), Some("per_page=100&page=2"));
}

#[test]
fn client_preserves_base_url_path_with_trailing_slash() {
    let client = GitHubClient::with_base_url(
        "token-123".to_string(),
        Url::parse("https://example.test/api/v3/").unwrap(),
    );

    let request = client.starred_request(3).unwrap();

    assert_eq!(request.url().path(), "/api/v3/user/starred");
    assert_eq!(request.url().query(), Some("per_page=100&page=3"));
}

#[tokio::test]
async fn fetch_starred_page_parses_successful_json() {
    let body = r#"[{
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
    }]"#;
    let server = TestServer::spawn(200, "application/json", body);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let repos = client.fetch_starred_page(1).await.unwrap();

    assert_eq!(repos.len(), 1);
    assert_eq!(repos[0].full_name, "tauri-apps/tauri");
    assert!(server
        .request()
        .contains("GET /user/starred?per_page=100&page=1 HTTP/1.1"));
}

#[tokio::test]
async fn fetch_starred_page_maps_non_success_to_bounded_redacted_github_error() {
    let token = "token-123";
    let body = format!(
        r#"{{"message":"Bad credentials {token} {}"}}"#,
        "x".repeat(1_000)
    );
    let server = TestServer::spawn(401, "application/json", &body);
    let client = GitHubClient::with_base_url(token.to_string(), server.url());

    let err = client.fetch_starred_page(1).await.unwrap_err();
    let message = err.to_string();

    assert!(matches!(err, AppError::GitHub(_)));
    assert!(message.contains("401 Unauthorized"));
    assert!(message.contains("Bad credentials"));
    assert!(!message.contains(token));
    assert!(message.contains("<redacted>"));
    assert!(message.len() < 300);
}

#[tokio::test]
async fn fetch_starred_page_maps_malformed_json_to_github_error() {
    let server = TestServer::spawn(200, "application/json", "not-json");
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let err = client.fetch_starred_page(1).await.unwrap_err();

    assert!(matches!(err, AppError::GitHub(_)));
}

struct TestServer {
    base_url: Url,
    handle: thread::JoinHandle<String>,
}

impl TestServer {
    fn spawn(status: u16, content_type: &str, body: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let content_type = content_type.to_string();
        let body = body.to_string();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let bytes = stream.read(&mut buffer).unwrap();
            let request = String::from_utf8_lossy(&buffer[..bytes]).to_string();
            let reason = match status {
                200 => "OK",
                401 => "Unauthorized",
                500 => "Internal Server Error",
                _ => "Test Status",
            };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
            request
        });

        Self { base_url, handle }
    }

    fn url(&self) -> Url {
        self.base_url.clone()
    }

    fn request(self) -> String {
        self.handle.join().unwrap()
    }
}
