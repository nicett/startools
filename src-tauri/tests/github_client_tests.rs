use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use startools_lib::{
    error::AppError,
    github::{GitHubAuthenticatedUser, GitHubClient, GitHubStarredRepository},
};
use url::Url;

#[test]
fn starred_repository_json_maps_required_fields() {
    let json = r#"{
      "starred_at": "2026-04-01T10:00:00Z",
      "repo": {
        "id": 1,
        "name": "tauri",
        "full_name": "tauri-apps/tauri",
        "owner": {"login": "tauri-apps", "type": "Organization"},
        "description": "Build smaller desktop apps",
        "language": "Rust",
        "stargazers_count": 90000,
        "forks_count": 2800,
        "watchers_count": 90000,
        "html_url": "https://github.com/tauri-apps/tauri",
        "visibility": "public",
        "archived": false,
        "disabled": false,
        "fork": false,
        "default_branch": "main",
        "homepage": "https://tauri.app",
        "open_issues_count": 42,
        "size": 12345,
        "has_issues": true,
        "has_discussions": true,
        "has_wiki": false,
        "has_pages": false,
        "topics": ["desktop", "rust"],
        "license": {"spdx_id": "MIT"},
        "created_at": "2020-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z",
        "pushed_at": "2026-01-02T00:00:00Z"
      }
    }"#;

    let rows: Vec<GitHubStarredRepository> = serde_json::from_str(&format!("[{json}]")).unwrap();
    let row = &rows[0];
    assert_eq!(row.starred_at, "2026-04-01T10:00:00Z");
    assert_eq!(row.repo.id, 1);
    assert_eq!(row.repo.owner.login, "tauri-apps");
    assert_eq!(row.repo.owner.owner_type.as_deref(), Some("Organization"));
    assert_eq!(row.repo.language.as_deref(), Some("Rust"));
    assert_eq!(row.repo.visibility.as_deref(), Some("public"));
    assert_eq!(row.repo.archived, Some(false));
    assert_eq!(row.repo.disabled, Some(false));
    assert_eq!(row.repo.fork, Some(false));
    assert_eq!(row.repo.default_branch.as_deref(), Some("main"));
    assert_eq!(row.repo.homepage.as_deref(), Some("https://tauri.app"));
    assert_eq!(row.repo.open_issues_count, Some(42));
    assert_eq!(row.repo.size, Some(12345));
    assert_eq!(row.repo.has_issues, Some(true));
    assert_eq!(row.repo.has_discussions, Some(true));
    assert_eq!(row.repo.has_wiki, Some(false));
    assert_eq!(row.repo.has_pages, Some(false));
    assert_eq!(row.repo.topics, vec!["desktop", "rust"]);
}

#[tokio::test]
async fn client_builds_authorized_request() {
    let client = GitHubClient::new("token-123".to_string());
    let request = client.starred_request(1).unwrap();
    assert_eq!(request.url().path(), "/user/starred");
    assert_eq!(request.url().query(), Some("per_page=100&page=1"));
    assert_eq!(
        request.headers().get("accept").unwrap().to_str().unwrap(),
        "application/vnd.github.star+json"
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
      "starred_at": "2026-04-01T10:00:00Z",
      "repo": {
        "id": 1,
        "name": "tauri",
        "full_name": "tauri-apps/tauri",
        "owner": {"login": "tauri-apps", "type": "Organization"},
        "description": "Build smaller desktop apps",
        "language": "Rust",
        "stargazers_count": 90000,
        "forks_count": 2800,
        "watchers_count": 90000,
        "html_url": "https://github.com/tauri-apps/tauri",
        "visibility": "public",
        "archived": false,
        "disabled": false,
        "fork": false,
        "default_branch": "main",
        "homepage": "https://tauri.app",
        "open_issues_count": 42,
        "size": 12345,
        "has_issues": true,
        "has_discussions": true,
        "has_wiki": false,
        "has_pages": false,
        "topics": ["desktop", "rust"],
        "license": {"spdx_id": "MIT"},
        "created_at": "2020-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z",
        "pushed_at": "2026-01-02T00:00:00Z"
      }
    }]"#;
    let server = TestServer::spawn(200, "application/json", body);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let rows = client.fetch_starred_page(1).await.unwrap();

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].starred_at, "2026-04-01T10:00:00Z");
    assert_eq!(rows[0].repo.full_name, "tauri-apps/tauri");
    assert_eq!(
        rows[0].repo.owner.owner_type.as_deref(),
        Some("Organization")
    );
    assert_eq!(rows[0].repo.visibility.as_deref(), Some("public"));
    let request = server.request();
    assert!(request.contains("GET /user/starred?per_page=100&page=1 HTTP/1.1"));
    assert!(request.contains("accept: application/vnd.github.star+json"));
}

#[tokio::test]
async fn fetch_starred_page_parses_when_optional_metadata_is_missing() {
    let body = r#"[{
      "starred_at": "2026-04-01T10:00:00Z",
      "repo": {
        "id": 2,
        "name": "core",
        "full_name": "example/core",
        "owner": {"login": "example"},
        "description": null,
        "language": null,
        "stargazers_count": 10,
        "forks_count": 1,
        "watchers_count": 10,
        "html_url": "https://github.com/example/core",
        "topics": [],
        "license": null,
        "created_at": "2020-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z",
        "pushed_at": null
      }
    }]"#;
    let server = TestServer::spawn(200, "application/json", body);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let rows = client.fetch_starred_page(1).await.unwrap();

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].starred_at, "2026-04-01T10:00:00Z");
    assert_eq!(rows[0].repo.owner.login, "example");
    assert_eq!(rows[0].repo.owner.owner_type, None);
    assert_eq!(rows[0].repo.visibility, None);
    assert_eq!(rows[0].repo.archived, None);
    assert_eq!(rows[0].repo.disabled, None);
    assert_eq!(rows[0].repo.fork, None);
    assert_eq!(rows[0].repo.default_branch, None);
    assert_eq!(rows[0].repo.homepage, None);
    assert_eq!(rows[0].repo.open_issues_count, None);
    assert_eq!(rows[0].repo.size, None);
    assert_eq!(rows[0].repo.has_issues, None);
    assert_eq!(rows[0].repo.has_discussions, None);
    assert_eq!(rows[0].repo.has_wiki, None);
    assert_eq!(rows[0].repo.has_pages, None);
}

#[tokio::test]
async fn fetch_starred_page_parses_partial_optional_metadata() {
    let body = r#"[{
      "starred_at": "2026-04-01T10:00:00Z",
      "repo": {
        "id": 3,
        "name": "partial",
        "full_name": "example/partial",
        "owner": {"login": "example", "type": "Organization"},
        "description": "Partial metadata example",
        "language": "Rust",
        "stargazers_count": 11,
        "forks_count": 2,
        "watchers_count": 11,
        "html_url": "https://github.com/example/partial",
        "visibility": "public",
        "fork": false,
        "default_branch": "main",
        "has_issues": true,
        "topics": ["sample"],
        "license": {"spdx_id": "MIT"},
        "created_at": "2020-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z",
        "pushed_at": "2026-01-02T00:00:00Z"
      }
    }]"#;
    let server = TestServer::spawn(200, "application/json", body);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let rows = client.fetch_starred_page(1).await.unwrap();

    let repo = &rows[0].repo;
    assert_eq!(rows[0].starred_at, "2026-04-01T10:00:00Z");
    assert_eq!(repo.owner.owner_type.as_deref(), Some("Organization"));
    assert_eq!(repo.visibility.as_deref(), Some("public"));
    assert_eq!(repo.fork, Some(false));
    assert_eq!(repo.default_branch.as_deref(), Some("main"));
    assert_eq!(repo.has_issues, Some(true));
    assert_eq!(repo.archived, None);
    assert_eq!(repo.disabled, None);
    assert_eq!(repo.homepage, None);
    assert_eq!(repo.open_issues_count, None);
    assert_eq!(repo.size, None);
    assert_eq!(repo.has_discussions, None);
    assert_eq!(repo.has_wiki, None);
    assert_eq!(repo.has_pages, None);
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

#[test]
fn authenticated_user_requires_numeric_id() {
    let user = serde_json::from_str::<GitHubAuthenticatedUser>(r#"{"login":"octo"}"#);

    assert!(user.is_err());
}

#[tokio::test]
async fn fetch_current_user_rejects_payloads_missing_numeric_id() {
    let server = TestServer::spawn(200, "application/json", r#"{"login":"octo"}"#);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let err = client.fetch_current_user().await.unwrap_err();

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
