use std::{collections::HashMap, time::Duration};

use startools_lib::github::{
    create_login_session, pkce_code_challenge, GitHubOAuthError, GitHubOAuthErrorKind,
    GitHubWebOAuthClient,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
    time::timeout,
};
use url::Url;

const CLIENT_ID: &str = "test-client-id";
const CLIENT_SECRET: &str = "test-client-secret";
const REDIRECT_URI: &str = "http://127.0.0.1:43123/callback";
const TEST_CODE: &str = "test-auth-code";
const TEST_VERIFIER: &str = "test-pkce-verifier";
const TEST_TOKEN: &str = "test-access-token";
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const TEST_IO_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug)]
struct CapturedRequest {
    request_line: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

#[test]
fn authorize_url_contains_expected_public_fields_and_no_secret() {
    let client = GitHubWebOAuthClient::new(
        CLIENT_ID.to_owned(),
        CLIENT_SECRET.to_owned(),
        REDIRECT_URI.to_owned(),
    );

    let authorize_url = client.authorize_url("test-state", "test-challenge");
    let fields = authorize_url.query_pairs().collect::<HashMap<_, _>>();

    assert_eq!(authorize_url.scheme(), "https");
    assert_eq!(authorize_url.host_str(), Some("github.com"));
    assert_eq!(authorize_url.path(), "/login/oauth/authorize");
    assert_eq!(fields.get("client_id"), Some(&CLIENT_ID.into()));
    assert_eq!(fields.get("redirect_uri"), Some(&REDIRECT_URI.into()));
    assert_eq!(fields.get("scope"), Some(&"read:user user:email".into()));
    assert!(
        fields
            .get("state")
            .is_some_and(|value| value == "test-state"),
        "authorization state mismatch"
    );
    assert!(
        fields
            .get("code_challenge")
            .is_some_and(|value| value == "test-challenge"),
        "PKCE challenge mismatch"
    );
    assert_eq!(fields.get("code_challenge_method"), Some(&"S256".into()));
    assert!(!authorize_url.as_str().contains(CLIENT_SECRET));
}

#[test]
fn exchange_request_posts_only_the_required_five_form_fields() {
    let client = GitHubWebOAuthClient::new(
        CLIENT_ID.to_owned(),
        CLIENT_SECRET.to_owned(),
        REDIRECT_URI.to_owned(),
    );

    let request = client.exchange_request(TEST_CODE, TEST_VERIFIER).unwrap();
    let form = decoded_form(request.body().unwrap().as_bytes().unwrap());

    assert_eq!(request.method(), reqwest::Method::POST);
    assert_eq!(
        request.url().as_str(),
        "https://github.com/login/oauth/access_token"
    );
    assert_eq!(request.headers().get("accept").unwrap(), "application/json");
    assert_eq!(
        request.headers().get("content-type").unwrap(),
        "application/x-www-form-urlencoded"
    );
    assert_form_fields(
        &form,
        &[
            ("client_id", CLIENT_ID),
            ("client_secret", CLIENT_SECRET),
            ("code", TEST_CODE),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", TEST_VERIFIER),
        ],
    );
}

#[test]
fn login_session_uses_pkce_and_redacts_all_sensitive_fields() {
    let session = create_login_session();
    let debug = format!("{session:?}");

    assert_eq!(session.state.len(), 32);
    assert!(session.state.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert!(session.code_verifier.len() >= 64);
    assert!(session.code_challenge == pkce_code_challenge(&session.code_verifier));
    assert!(!debug.contains(&session.state));
    assert!(!debug.contains(&session.code_verifier));
    assert!(!debug.contains(&session.code_challenge));
}

#[test]
fn client_debug_redacts_client_secret() {
    let client = GitHubWebOAuthClient::new(
        CLIENT_ID.to_owned(),
        CLIENT_SECRET.to_owned(),
        REDIRECT_URI.to_owned(),
    );

    assert!(!format!("{client:?}").contains(CLIENT_SECRET));
}

#[tokio::test]
async fn exchange_code_posts_form_and_parses_valid_token() {
    let body = format!(
        r#"{{"access_token":"{TEST_TOKEN}","token_type":"bearer","scope":"read:user,user:email"}}"#
    );
    let (client, server) = client_with_response("200 OK", body).await;

    let result = client.exchange_code(TEST_CODE, TEST_VERIFIER).await;
    let request = await_server(server).await;

    let token = result.unwrap();
    assert!(token.access_token == TEST_TOKEN, "access token mismatch");
    assert_eq!(token.token_type, "bearer");
    assert_eq!(token.scope, "read:user,user:email");
    assert_eq!(request.request_line, "POST /oauth HTTP/1.1");
    assert_eq!(request.headers.get("accept").unwrap(), "application/json");
    assert_form_fields(
        &decoded_form(&request.body),
        &[
            ("client_id", CLIENT_ID),
            ("client_secret", CLIENT_SECRET),
            ("code", TEST_CODE),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", TEST_VERIFIER),
        ],
    );
}

#[tokio::test]
async fn exchange_code_accepts_case_insensitive_bearer_token_type() {
    let body =
        format!(r#"{{"access_token":"{TEST_TOKEN}","token_type":"BeArEr","scope":"read:user"}}"#);
    let (client, server) = client_with_response("200 OK", body).await;

    let token = client
        .exchange_code(TEST_CODE, TEST_VERIFIER)
        .await
        .unwrap();
    await_server(server).await;

    assert_eq!(token.token_type, "BeArEr");
}

#[tokio::test]
async fn non_success_redirect_and_transport_errors_are_safe() {
    let raw_body = format!(
        r#"{{"error":"test-raw-body","code":"{TEST_CODE}","access_token":"{TEST_TOKEN}"}}"#
    );
    let (client, server) = client_with_response("502 Bad Gateway", raw_body.clone()).await;
    let result = client.exchange_code(TEST_CODE, TEST_VERIFIER).await;
    await_server(server).await;
    assert_safe_error(
        result.unwrap_err(),
        GitHubOAuthErrorKind::Http,
        &[
            &raw_body,
            CLIENT_SECRET,
            TEST_CODE,
            TEST_VERIFIER,
            TEST_TOKEN,
        ],
    );

    for status in ["301 Moved Permanently", "302 Found"] {
        let target_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let target_url = format!("http://{}/target", target_listener.local_addr().unwrap());
        let target_server = tokio::spawn(async move {
            timeout(Duration::from_millis(400), target_listener.accept())
                .await
                .is_ok()
        });
        let response = format!(
            "HTTP/1.1 {status}\r\nlocation: {target_url}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        )
        .into_bytes();
        let (client, redirect_server) = client_with_raw_response(response, Duration::ZERO).await;
        let result = client.exchange_code(TEST_CODE, TEST_VERIFIER).await;
        await_server(redirect_server).await;
        assert_safe_error(
            result.unwrap_err(),
            GitHubOAuthErrorKind::Http,
            &[CLIENT_SECRET, TEST_CODE, TEST_VERIFIER, TEST_TOKEN],
        );
        assert!(
            !await_server(target_server).await,
            "client followed redirect"
        );
    }

    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let url = Url::parse(&format!("http://{}/oauth", listener.local_addr().unwrap())).unwrap();
    let client = GitHubWebOAuthClient::with_endpoint_urls(
        CLIENT_ID.to_owned(),
        CLIENT_SECRET.to_owned(),
        REDIRECT_URI.to_owned(),
        url.clone(),
        url,
    );
    let server = tokio::spawn(async move {
        let (mut socket, _) = timeout(TEST_IO_TIMEOUT, listener.accept())
            .await
            .expect("timed out waiting for transport test connection")
            .expect("transport test listener failed");
        socket.shutdown().await.unwrap();
    });
    let result = client.exchange_code(TEST_CODE, TEST_VERIFIER).await;
    await_server(server).await;
    assert_safe_error(
        result.unwrap_err(),
        GitHubOAuthErrorKind::Transport,
        &[CLIENT_SECRET, TEST_CODE, TEST_VERIFIER, TEST_TOKEN],
    );
}

#[tokio::test]
async fn non_success_response_is_http_even_when_it_declares_an_oversized_body() {
    let response = format!(
        "HTTP/1.1 502 Bad Gateway\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        MAX_RESPONSE_BYTES + 1
    )
    .into_bytes();
    let (client, server) = client_with_raw_response(response, Duration::from_secs(1)).await;

    let result = timeout(
        Duration::from_millis(300),
        client.exchange_code(TEST_CODE, TEST_VERIFIER),
    )
    .await
    .expect("non-success response should fail before reading its body");
    await_server(server).await;

    assert_safe_error(
        result.unwrap_err(),
        GitHubOAuthErrorKind::Http,
        &[CLIENT_SECRET, TEST_CODE, TEST_VERIFIER, TEST_TOKEN],
    );
}

#[tokio::test]
async fn malformed_mixed_null_whitespace_and_non_bearer_responses_are_rejected() {
    let malformed = [
        r#"not-json"#,
        r#"null"#,
        r#"[]"#,
        r#"{"error":"test-error","access_token":"test-access-token","token_type":"bearer","scope":"read:user"}"#,
        r#"{"access_token":null,"token_type":"bearer","scope":"read:user"}"#,
        r#"{"access_token":"test-access-token","token_type":null,"scope":"read:user"}"#,
        r#"{"access_token":"test-access-token","token_type":"bearer","scope":null}"#,
        r#"{"access_token":"","token_type":"bearer","scope":"read:user"}"#,
        r#"{"access_token":"test-access-token","token_type":"","scope":"read:user"}"#,
        r#"{"access_token":"test-access-token","token_type":"bearer","scope":""}"#,
        r#"{"access_token":" test-access-token ","token_type":"bearer","scope":"read:user"}"#,
        r#"{"access_token":"test-access-token","token_type":" bearer ","scope":"read:user"}"#,
        r#"{"access_token":"test-access-token","token_type":"bearer","scope":" read:user "}"#,
        r#"{"access_token":"test-access-token","token_type":"mac","scope":"read:user"}"#,
    ];

    for body in malformed {
        let (client, server) = client_with_response("200 OK", body.to_owned()).await;
        let result = client.exchange_code(TEST_CODE, TEST_VERIFIER).await;
        await_server(server).await;
        assert_safe_error(
            result.unwrap_err(),
            GitHubOAuthErrorKind::MalformedResponse,
            &[body, CLIENT_SECRET, TEST_CODE, TEST_VERIFIER, TEST_TOKEN],
        );
    }
}

#[tokio::test]
async fn oversized_and_exactly_bounded_responses_have_safe_classification() {
    let oversized_headers = format!(
        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        MAX_RESPONSE_BYTES + 1
    )
    .into_bytes();
    let (client, server) =
        client_with_raw_response(oversized_headers, Duration::from_secs(1)).await;
    let result = timeout(
        Duration::from_millis(300),
        client.exchange_code(TEST_CODE, TEST_VERIFIER),
    )
    .await
    .expect("declared oversized response should fail before reading its body");
    await_server(server).await;
    assert_safe_error(
        result.unwrap_err(),
        GitHubOAuthErrorKind::ResponseTooLarge,
        &[CLIENT_SECRET, TEST_CODE, TEST_VERIFIER, TEST_TOKEN],
    );

    let chunked_body = "x".repeat(MAX_RESPONSE_BYTES + 1);
    let chunked = format!(
        "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n{:X}\r\n{chunked_body}\r\n0\r\n\r\n",
        chunked_body.len()
    )
    .into_bytes();
    let (client, server) = client_with_raw_response(chunked, Duration::ZERO).await;
    let result = client.exchange_code(TEST_CODE, TEST_VERIFIER).await;
    await_server(server).await;
    assert_safe_error(
        result.unwrap_err(),
        GitHubOAuthErrorKind::ResponseTooLarge,
        &[CLIENT_SECRET, TEST_CODE, TEST_VERIFIER, TEST_TOKEN],
    );

    let exact_body = "x".repeat(MAX_RESPONSE_BYTES);
    let (client, server) = client_with_response("200 OK", exact_body.clone()).await;
    let result = client.exchange_code(TEST_CODE, TEST_VERIFIER).await;
    await_server(server).await;
    assert_safe_error(
        result.unwrap_err(),
        GitHubOAuthErrorKind::MalformedResponse,
        &[
            &exact_body,
            CLIENT_SECRET,
            TEST_CODE,
            TEST_VERIFIER,
            TEST_TOKEN,
        ],
    );
}

#[test]
fn every_oauth_error_rendering_is_safe() {
    for (kind, expected_message) in [
        (
            GitHubOAuthErrorKind::Transport,
            "Could not connect to GitHub",
        ),
        (
            GitHubOAuthErrorKind::Http,
            "GitHub returned an unsuccessful response",
        ),
        (
            GitHubOAuthErrorKind::ResponseTooLarge,
            "GitHub returned an oversized response",
        ),
        (
            GitHubOAuthErrorKind::MalformedResponse,
            "GitHub returned an invalid response",
        ),
    ] {
        let error = GitHubOAuthError::new(kind);
        assert_eq!(error.to_string(), expected_message);
        assert_safe_error(
            error,
            kind,
            &[
                CLIENT_SECRET,
                TEST_CODE,
                TEST_VERIFIER,
                TEST_TOKEN,
                "test-raw-body",
            ],
        );
    }
}

fn decoded_form(body: &[u8]) -> Vec<(String, String)> {
    url::form_urlencoded::parse(body).into_owned().collect()
}

fn assert_form_fields(form: &[(String, String)], expected: &[(&str, &str)]) {
    assert_eq!(form.len(), expected.len(), "unexpected form field count");
    for (expected_name, expected_value) in expected {
        let matching = form
            .iter()
            .filter(|(name, _)| name == expected_name)
            .collect::<Vec<_>>();
        assert_eq!(matching.len(), 1, "expected exactly one {expected_name}");
        assert!(
            matching[0].1 == *expected_value,
            "{expected_name} form field value mismatch"
        );
    }
}

fn assert_safe_error(
    error: GitHubOAuthError,
    expected_kind: GitHubOAuthErrorKind,
    forbidden: &[&str],
) {
    fn assert_std_error(_: &(dyn std::error::Error + 'static)) {}

    assert_eq!(error.kind(), expected_kind);
    assert_std_error(&error);
    let rendered = format!("{error:?} {error}");
    for value in forbidden {
        assert!(
            !rendered.contains(value),
            "safe error exposed a forbidden fixture"
        );
    }
}

async fn await_server<T>(server: JoinHandle<T>) -> T {
    timeout(TEST_IO_TIMEOUT, server)
        .await
        .expect("timed out waiting for OAuth test server")
        .expect("OAuth test server failed")
}

async fn client_with_response(
    status: &'static str,
    body: String,
) -> (GitHubWebOAuthClient, JoinHandle<CapturedRequest>) {
    let response = format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes();
    client_with_raw_response(response, Duration::ZERO).await
}

async fn client_with_raw_response(
    response: Vec<u8>,
    hold_after_write: Duration,
) -> (GitHubWebOAuthClient, JoinHandle<CapturedRequest>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let url = Url::parse(&format!("http://{}/oauth", listener.local_addr().unwrap())).unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, request) = accept_request(&listener).await;
        socket.write_all(&response).await.unwrap();
        if !hold_after_write.is_zero() {
            tokio::time::sleep(hold_after_write).await;
        }
        request
    });
    (
        GitHubWebOAuthClient::with_endpoint_urls(
            CLIENT_ID.to_owned(),
            CLIENT_SECRET.to_owned(),
            REDIRECT_URI.to_owned(),
            Url::parse("http://127.0.0.1:43123/authorize").unwrap(),
            url,
        ),
        server,
    )
}

async fn accept_request(listener: &TcpListener) -> (TcpStream, CapturedRequest) {
    let (mut socket, _) = timeout(TEST_IO_TIMEOUT, listener.accept())
        .await
        .expect("timed out waiting for OAuth request")
        .unwrap();
    let request = read_request(&mut socket).await;
    (socket, request)
}

async fn read_request(socket: &mut TcpStream) -> CapturedRequest {
    let mut request = Vec::new();
    let header_end = loop {
        let mut chunk = [0_u8; 1024];
        let read = timeout(TEST_IO_TIMEOUT, socket.read(&mut chunk))
            .await
            .expect("timed out reading OAuth request headers")
            .unwrap();
        assert!(read > 0, "client closed before sending request headers");
        request.extend_from_slice(&chunk[..read]);
        if let Some(index) = request.windows(4).position(|window| window == b"\r\n\r\n") {
            break index + 4;
        }
    };

    let header_text = String::from_utf8(request[..header_end].to_vec()).unwrap();
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap().to_owned();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_owned()))
        .collect::<HashMap<_, _>>();
    let content_length = headers
        .get("content-length")
        .expect("request includes Content-Length")
        .parse::<usize>()
        .unwrap();
    while request.len() < header_end + content_length {
        let mut chunk = [0_u8; 1024];
        let read = timeout(TEST_IO_TIMEOUT, socket.read(&mut chunk))
            .await
            .expect("timed out reading OAuth request body")
            .unwrap();
        assert!(read > 0, "client closed before sending request body");
        request.extend_from_slice(&chunk[..read]);
    }

    CapturedRequest {
        request_line,
        headers,
        body: request[header_end..header_end + content_length].to_vec(),
    }
}
