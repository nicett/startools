use std::collections::HashMap;

use startools_lib::github::{
    GitHubDeviceFlowError, GitHubDeviceFlowErrorKind, GitHubDeviceTokenPoll, GitHubOAuthClient,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};
use url::Url;

const CLIENT_ID: &str = "Iv1.local";
const DEVICE_CODE: &str = "device-code-sensitive";
const ACCESS_TOKEN: &str = "gho_access-token-sensitive";

#[derive(Debug)]
struct CapturedRequest {
    request_line: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

#[test]
fn device_code_request_uses_device_endpoint_and_public_fields_only() {
    let client = GitHubOAuthClient::new(CLIENT_ID.to_string());
    let request = client.device_code_request().unwrap();
    let form = request_form(&request);

    assert_eq!(request.method(), reqwest::Method::POST);
    assert_eq!(
        request.url().as_str(),
        "https://github.com/login/device/code"
    );
    assert_eq!(request.headers().get("accept").unwrap(), "application/json");
    assert_eq!(
        form,
        HashMap::from([
            ("client_id".to_string(), CLIENT_ID.to_string()),
            ("scope".to_string(), "read:user user:email".to_string()),
        ])
    );
    assert_forbidden_fields_absent(&form);
}

#[test]
fn token_poll_request_uses_device_grant_and_public_fields_only() {
    let client = GitHubOAuthClient::new(CLIENT_ID.to_string());
    let request = client.token_poll_request(DEVICE_CODE).unwrap();
    let form = request_form(&request);

    assert_eq!(request.method(), reqwest::Method::POST);
    assert_eq!(
        request.url().as_str(),
        "https://github.com/login/oauth/access_token"
    );
    assert_eq!(request.headers().get("accept").unwrap(), "application/json");
    assert_eq!(
        form,
        HashMap::from([
            ("client_id".to_string(), CLIENT_ID.to_string()),
            ("device_code".to_string(), DEVICE_CODE.to_string()),
            (
                "grant_type".to_string(),
                "urn:ietf:params:oauth:grant-type:device_code".to_string(),
            ),
        ])
    );
    assert_forbidden_fields_absent(&form);
}

#[tokio::test]
async fn request_device_code_posts_form_and_parses_valid_response_with_default_interval() {
    let body = format!(
        r#"{{"device_code":"{DEVICE_CODE}","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900}}"#
    );
    let (client, server) = client_with_response("200 OK", body).await;

    let result = client.request_device_code().await;
    let request = server.await.unwrap();

    let code = result.unwrap();
    assert_eq!(code.device_code, DEVICE_CODE);
    assert_eq!(code.user_code, "ABCD-EFGH");
    assert_eq!(code.verification_uri, "https://github.com/login/device");
    assert_eq!(code.expires_in, 900);
    assert_eq!(code.interval, 5);
    assert_eq!(request.request_line, "POST /oauth HTTP/1.1");
    assert_eq!(request.headers.get("accept").unwrap(), "application/json");
    assert_eq!(
        decoded_form(&request.body),
        HashMap::from([
            ("client_id".to_string(), CLIENT_ID.to_string()),
            ("scope".to_string(), "read:user user:email".to_string()),
        ])
    );
}

#[tokio::test]
async fn poll_access_token_posts_form_and_parses_valid_response() {
    let body = format!(
        r#"{{"access_token":"{ACCESS_TOKEN}","token_type":"bearer","scope":"read:user,user:email"}}"#
    );
    let (client, server) = client_with_response("200 OK", body).await;

    let result = client.poll_access_token(DEVICE_CODE).await;
    let request = server.await.unwrap();

    assert_eq!(
        result.unwrap(),
        GitHubDeviceTokenPoll::Authorized(startools_lib::github::GitHubAccessToken {
            access_token: ACCESS_TOKEN.to_string(),
            token_type: "bearer".to_string(),
            scope: "read:user,user:email".to_string(),
        })
    );
    assert_eq!(request.request_line, "POST /oauth HTTP/1.1");
    assert_eq!(request.headers.get("accept").unwrap(), "application/json");
    assert_eq!(
        decoded_form(&request.body),
        HashMap::from([
            ("client_id".to_string(), CLIENT_ID.to_string()),
            ("device_code".to_string(), DEVICE_CODE.to_string()),
            (
                "grant_type".to_string(),
                "urn:ietf:params:oauth:grant-type:device_code".to_string(),
            ),
        ])
    );
}

#[tokio::test]
async fn token_poll_maps_authorization_pending() {
    assert_poll_response(
        r#"{"error":"authorization_pending"}"#,
        Ok(GitHubDeviceTokenPoll::Pending),
    )
    .await;
}

#[tokio::test]
async fn token_poll_maps_slow_down() {
    assert_poll_response(
        r#"{"error":"slow_down"}"#,
        Ok(GitHubDeviceTokenPoll::SlowDown),
    )
    .await;
}

#[tokio::test]
async fn token_poll_maps_expired_token() {
    assert_poll_error("expired_token", GitHubDeviceFlowErrorKind::Expired).await;
}

#[tokio::test]
async fn token_poll_maps_access_denied() {
    assert_poll_error("access_denied", GitHubDeviceFlowErrorKind::AccessDenied).await;
}

#[tokio::test]
async fn token_poll_maps_device_flow_disabled() {
    assert_poll_error(
        "device_flow_disabled",
        GitHubDeviceFlowErrorKind::DeviceFlowDisabled,
    )
    .await;
}

#[tokio::test]
async fn token_poll_maps_incorrect_client_credentials() {
    assert_poll_error(
        "incorrect_client_credentials",
        GitHubDeviceFlowErrorKind::InvalidClient,
    )
    .await;
}

#[tokio::test]
async fn malformed_device_code_success_fields_are_rejected() {
    let malformed = [
        r#"{"device_code":"","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900}"#,
        r#"{"device_code":"device","user_code":"","verification_uri":"https://github.com/login/device","expires_in":900}"#,
        r#"{"device_code":"device","user_code":"ABCD-EFGH","verification_uri":"","expires_in":900}"#,
        r#"{"device_code":"device","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":0}"#,
        r#"{"device_code":"device","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device"}"#,
    ];

    for body in malformed {
        let (client, server) = client_with_response("200 OK", body.to_string()).await;
        let result = client.request_device_code().await;
        server.await.unwrap();
        assert_safe_error(
            result.unwrap_err(),
            GitHubDeviceFlowErrorKind::MalformedResponse,
            &[body, DEVICE_CODE, ACCESS_TOKEN],
        );
    }
}

#[tokio::test]
async fn malformed_token_success_and_error_json_are_rejected() {
    let malformed = [
        r#"{"access_token":"","token_type":"bearer","scope":"read:user"}"#,
        r#"{"access_token":"token"}"#,
        r#"{"error":"unexpected_error","error_description":"raw oauth detail"}"#,
        r#"{"error":""}"#,
        r#"{"error":42}"#,
        r#"not-json"#,
    ];

    for body in malformed {
        let (client, server) = client_with_response("200 OK", body.to_string()).await;
        let result = client.poll_access_token(DEVICE_CODE).await;
        server.await.unwrap();
        assert_safe_error(
            result.unwrap_err(),
            GitHubDeviceFlowErrorKind::MalformedResponse,
            &[body, DEVICE_CODE, ACCESS_TOKEN, "raw oauth detail"],
        );
    }
}

#[tokio::test]
async fn non_success_http_status_returns_safe_http_error() {
    let raw_body = format!(
        r#"{{"error":"server_error","device_code":"{DEVICE_CODE}","access_token":"{ACCESS_TOKEN}"}}"#
    );
    let (client, server) = client_with_response("502 Bad Gateway", raw_body.clone()).await;

    let result = client.poll_access_token(DEVICE_CODE).await;
    server.await.unwrap();

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::Http,
        &[&raw_body, DEVICE_CODE, ACCESS_TOKEN, "server_error"],
    );
}

#[tokio::test]
async fn transport_failure_returns_safe_transport_error() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let url = Url::parse(&format!("http://{address}/oauth")).unwrap();
    let client = GitHubOAuthClient::with_endpoint_urls(CLIENT_ID.to_string(), url.clone(), url);

    let result = client.poll_access_token(DEVICE_CODE).await;

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::Transport,
        &[DEVICE_CODE, ACCESS_TOKEN],
    );
}

#[tokio::test]
async fn response_larger_than_64_kib_is_rejected_without_exposing_body() {
    let raw_body = format!("{ACCESS_TOKEN}{}", "x".repeat(64 * 1024));
    let (client, server) = client_with_response("200 OK", raw_body.clone()).await;

    let result = client.poll_access_token(DEVICE_CODE).await;
    server.await.unwrap();

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::ResponseTooLarge,
        &[&raw_body, DEVICE_CODE, ACCESS_TOKEN],
    );
}

fn request_form(request: &reqwest::Request) -> HashMap<String, String> {
    decoded_form(request.body().unwrap().as_bytes().unwrap())
}

fn decoded_form(body: &[u8]) -> HashMap<String, String> {
    url::form_urlencoded::parse(body).into_owned().collect()
}

fn assert_forbidden_fields_absent(form: &HashMap<String, String>) {
    for forbidden in [
        "client_secret",
        "redirect_uri",
        "code",
        "code_verifier",
        "code_challenge",
    ] {
        assert!(!form.contains_key(forbidden), "found forbidden {forbidden}");
    }
}

async fn assert_poll_error(error_name: &str, expected_kind: GitHubDeviceFlowErrorKind) {
    let body = format!(
        r#"{{"error":"{error_name}","error_description":"raw oauth detail","device_code":"{DEVICE_CODE}","access_token":"{ACCESS_TOKEN}"}}"#
    );
    let (client, server) = client_with_response("200 OK", body.clone()).await;
    let result = client.poll_access_token(DEVICE_CODE).await;
    server.await.unwrap();
    assert_safe_error(
        result.unwrap_err(),
        expected_kind,
        &[&body, "raw oauth detail", DEVICE_CODE, ACCESS_TOKEN],
    );
}

async fn assert_poll_response(
    body: &str,
    expected: Result<GitHubDeviceTokenPoll, GitHubDeviceFlowError>,
) {
    let (client, server) = client_with_response("200 OK", body.to_string()).await;
    let result = client.poll_access_token(DEVICE_CODE).await;
    server.await.unwrap();
    assert_eq!(result, expected);
}

fn assert_safe_error(
    error: GitHubDeviceFlowError,
    expected_kind: GitHubDeviceFlowErrorKind,
    forbidden: &[&str],
) {
    assert_eq!(error.kind(), expected_kind);
    let rendered = format!("{} {error:?}", error.safe_message());
    for value in forbidden {
        assert!(
            !value.is_empty() && !rendered.contains(value),
            "safe error exposed forbidden response data"
        );
    }
}

async fn client_with_response(
    status: &'static str,
    body: String,
) -> (GitHubOAuthClient, JoinHandle<CapturedRequest>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let url = Url::parse(&format!("http://{address}/oauth")).unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let request = read_request(&mut socket).await;
        let response = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        request
    });
    (
        GitHubOAuthClient::with_endpoint_urls(CLIENT_ID.to_string(), url.clone(), url),
        server,
    )
}

async fn read_request(socket: &mut tokio::net::TcpStream) -> CapturedRequest {
    let mut request = Vec::new();
    let header_end = loop {
        let mut chunk = [0_u8; 1024];
        let read = socket.read(&mut chunk).await.unwrap();
        assert!(read > 0, "client closed before sending request headers");
        request.extend_from_slice(&chunk[..read]);
        if let Some(index) = request.windows(4).position(|window| window == b"\r\n\r\n") {
            break index + 4;
        }
    };

    let header_text = String::from_utf8(request[..header_end].to_vec()).unwrap();
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap().to_string();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_string()))
        .collect::<HashMap<_, _>>();
    let content_length = headers
        .get("content-length")
        .expect("request includes Content-Length")
        .parse::<usize>()
        .unwrap();
    while request.len() < header_end + content_length {
        let mut chunk = [0_u8; 1024];
        let read = socket.read(&mut chunk).await.unwrap();
        assert!(read > 0, "client closed before sending the request body");
        request.extend_from_slice(&chunk[..read]);
    }

    CapturedRequest {
        request_line,
        headers,
        body: request[header_end..header_end + content_length].to_vec(),
    }
}
