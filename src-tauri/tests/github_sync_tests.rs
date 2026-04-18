use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use serde_json::json;
use startools_lib::{
    domain::TaskKind,
    github::{sync_starred_repositories, GitHubClient},
    storage::{Db, RepositoryInput},
};
use url::Url;

#[tokio::test]
async fn sync_starred_repositories_paginates_upserts_and_marks_missing_starred_state() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();
    db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 999,
        owner: "old".to_string(),
        name: "stale".to_string(),
        description: None,
        primary_language: None,
        stars: 1,
        forks: 0,
        html_url: "https://github.com/old/stale".to_string(),
        is_starred: true,
    })
    .await
    .unwrap();

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "login": "octo" })),
        ResponseSpec::json(
            200,
            json!([
                {
                    "starred_at": "2026-04-01T10:00:00Z",
                    "repo": {
                        "id": 101,
                        "name": "tauri",
                        "full_name": "tauri-apps/tauri",
                        "owner": { "login": "tauri-apps", "type": "Organization" },
                        "description": "Desktop apps",
                        "language": "Rust",
                        "stargazers_count": 100,
                        "forks_count": 10,
                        "watchers_count": 100,
                        "html_url": "https://github.com/tauri-apps/tauri",
                        "visibility": "public",
                        "archived": false,
                        "disabled": false,
                        "fork": false,
                        "default_branch": "main",
                        "homepage": "https://tauri.app",
                        "open_issues_count": 7,
                        "size": 1234,
                        "has_issues": true,
                        "has_discussions": false,
                        "has_wiki": true,
                        "has_pages": false,
                        "topics": ["desktop"],
                        "license": { "spdx_id": "MIT" },
                        "created_at": "2020-01-01T00:00:00Z",
                        "updated_at": "2026-01-01T00:00:00Z",
                        "pushed_at": "2026-01-02T00:00:00Z"
                    }
                }
            ]),
        ),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.pages_fetched, 2);
    assert_eq!(result.starred_seen, 1);
    assert_eq!(result.repositories_upserted, 1);
    assert_eq!(result.repositories_unstarred, 1);
    assert_eq!(result.analysis_tasks_enqueued, 1);

    let active: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM repositories WHERE account_id = ?1 AND github_id = 101 AND is_starred = 1",
    )
    .bind(account_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(active.0, 1);

    let stale: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM repositories WHERE account_id = ?1 AND github_id = 999 AND is_starred = 0",
    )
    .bind(account_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(stale.0, 1);

    let analyze_tasks: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM tasks WHERE kind = 'analyze_repo' AND json_extract(payload_json, '$.repository_id') = (SELECT id FROM repositories WHERE github_id = 101)",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(analyze_tasks.0, 1);

    let requests = server.requests();
    assert!(requests[0].starts_with("GET /user HTTP/1.1"));
    assert!(requests[1].starts_with("GET /user/starred?per_page=100&page=1 HTTP/1.1"));
    assert!(requests[2].starts_with("GET /user/starred?per_page=100&page=2 HTTP/1.1"));
    assert!(requests[1].contains("accept: application/vnd.github.star+json"));
}

#[tokio::test]
async fn sync_starred_repositories_skips_duplicate_pending_analysis_tasks() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();
    let repository_id = db
        .upsert_repository(RepositoryInput {
            account_id,
            github_id: 101,
            owner: "tauri-apps".to_string(),
            name: "tauri".to_string(),
            description: Some("Desktop apps".to_string()),
            primary_language: Some("Rust".to_string()),
            stars: 100,
            forks: 10,
            html_url: "https://github.com/tauri-apps/tauri".to_string(),
            is_starred: true,
        })
        .await
        .unwrap();
    db.enqueue_task(startools_lib::storage::NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "login": "octo" })),
        ResponseSpec::json(
            200,
            json!([
                {
                    "starred_at": "2026-04-01T10:00:00Z",
                    "repo": {
                        "id": 101,
                        "name": "tauri",
                        "full_name": "tauri-apps/tauri",
                        "owner": { "login": "tauri-apps", "type": "Organization" },
                        "description": "Desktop apps",
                        "language": "Rust",
                        "stargazers_count": 100,
                        "forks_count": 10,
                        "watchers_count": 100,
                        "html_url": "https://github.com/tauri-apps/tauri",
                        "visibility": "public",
                        "archived": false,
                        "disabled": false,
                        "fork": false,
                        "default_branch": "main",
                        "homepage": "https://tauri.app",
                        "open_issues_count": 7,
                        "size": 1234,
                        "has_issues": true,
                        "has_discussions": false,
                        "has_wiki": true,
                        "has_pages": false,
                        "topics": ["desktop"],
                        "license": { "spdx_id": "MIT" },
                        "created_at": "2020-01-01T00:00:00Z",
                        "updated_at": "2026-01-01T00:00:00Z",
                        "pushed_at": "2026-01-02T00:00:00Z"
                    }
                }
            ]),
        ),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.analysis_tasks_enqueued, 0);

    let analyze_tasks: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM tasks WHERE kind = 'analyze_repo' AND json_extract(payload_json, '$.repository_id') = ?1",
    )
    .bind(repository_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(analyze_tasks.0, 1);
}

struct ResponseSpec {
    status: u16,
    content_type: String,
    body: String,
}

impl ResponseSpec {
    fn json(status: u16, body: serde_json::Value) -> Self {
        Self {
            status,
            content_type: "application/json".to_string(),
            body: body.to_string(),
        }
    }
}

struct MultiRequestServer {
    base_url: Url,
    handle: thread::JoinHandle<Vec<String>>,
}

impl MultiRequestServer {
    fn spawn(responses: Vec<ResponseSpec>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let handle = thread::spawn(move || {
            let mut requests = Vec::with_capacity(responses.len());
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0; 8192];
                let bytes = stream.read(&mut buffer).unwrap();
                let request = String::from_utf8_lossy(&buffer[..bytes]).to_string();
                requests.push(request);
                let reason = match response.status {
                    200 => "OK",
                    401 => "Unauthorized",
                    500 => "Internal Server Error",
                    _ => "Test Status",
                };
                let payload = format!(
                    "HTTP/1.1 {} {}\r\ncontent-type: {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                    response.status,
                    reason,
                    response.content_type,
                    response.body.len(),
                    response.body
                );
                stream.write_all(payload.as_bytes()).unwrap();
            }
            requests
        });

        Self { base_url, handle }
    }

    fn url(&self) -> Url {
        self.base_url.clone()
    }

    fn requests(self) -> Vec<String> {
        self.handle.join().unwrap()
    }
}
