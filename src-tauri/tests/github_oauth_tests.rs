use std::{collections::HashMap, time::Duration};

use startools_lib::github::{
    GitHubAccessToken, GitHubDeviceCode, GitHubDeviceFlowError, GitHubDeviceFlowErrorKind,
    GitHubDeviceTokenPoll, GitHubOAuthClient,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
    time::timeout,
};
use url::Url;

const CLIENT_ID: &str = "Iv1.local";
const DEVICE_CODE: &str = "device-code-sensitive";
const ACCESS_TOKEN: &str = "gho_access-token-sensitive";
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const TEST_IO_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug)]
struct CapturedRequest {
    request_line: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

#[test]
fn sensitive_oauth_models_use_redacted_debug() {
    let token_secret = "debug-access-token-sample";
    let device_secret = "debug-device-code-sample";
    let user_secret = "DEBUG-USER-CODE";
    let token = GitHubAccessToken {
        access_token: token_secret.to_string(),
        token_type: "bearer".to_string(),
        scope: "read:user".to_string(),
    };
    let device_code = GitHubDeviceCode {
        device_code: device_secret.to_string(),
        user_code: user_secret.to_string(),
        verification_uri: "https://github.com/login/device".to_string(),
        expires_in: 900,
        interval: 5,
    };
    let poll = GitHubDeviceTokenPoll::Authorized(token.clone());

    let token_debug = format!("{token:?}");
    let device_debug = format!("{device_code:?}");
    let poll_debug = format!("{poll:?}");

    assert!(!token_debug.contains(token_secret));
    assert!(!device_debug.contains(device_secret));
    assert!(!device_debug.contains(user_secret));
    assert!(!poll_debug.contains(token_secret));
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
        request.headers().get("content-type").unwrap(),
        "application/x-www-form-urlencoded"
    );
    assert_form_fields(
        &form,
        &[("client_id", CLIENT_ID), ("scope", "read:user user:email")],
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
        request.headers().get("content-type").unwrap(),
        "application/x-www-form-urlencoded"
    );
    assert_form_fields(
        &form,
        &[
            ("client_id", CLIENT_ID),
            ("device_code", DEVICE_CODE),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ],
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
        request.headers.get("content-type").unwrap(),
        "application/x-www-form-urlencoded"
    );
    assert_form_fields(
        &decoded_form(&request.body),
        &[("client_id", CLIENT_ID), ("scope", "read:user user:email")],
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
        request.headers.get("content-type").unwrap(),
        "application/x-www-form-urlencoded"
    );
    assert_form_fields(
        &decoded_form(&request.body),
        &[
            ("client_id", CLIENT_ID),
            ("device_code", DEVICE_CODE),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ],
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
async fn token_poll_maps_incorrect_device_code_to_expired() {
    assert_poll_error("incorrect_device_code", GitHubDeviceFlowErrorKind::Expired).await;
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
async fn whitespace_device_code_fields_and_explicit_zero_interval_are_rejected() {
    let malformed = [
        r#"{"device_code":"   ","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#,
        r#"{"device_code":"device","user_code":" \t ","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#,
        r#"{"device_code":"device","user_code":"ABCD-EFGH","verification_uri":" \n ","expires_in":900,"interval":5}"#,
        r#"{"device_code":"device","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900,"interval":0}"#,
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
async fn mixed_success_error_and_non_string_error_fields_are_rejected() {
    let malformed = [
        r#"{"error":"authorization_pending","access_token":"token","token_type":"bearer","scope":"read:user"}"#,
        r#"{"error":42}"#,
    ];

    for body in malformed {
        let (client, server) = client_with_response("200 OK", body.to_string()).await;
        let result = client.poll_access_token(DEVICE_CODE).await;
        server.await.unwrap();
        assert_safe_error(
            result.unwrap_err(),
            GitHubDeviceFlowErrorKind::MalformedResponse,
            &[body, DEVICE_CODE, ACCESS_TOKEN],
        );
    }
}

#[tokio::test]
async fn null_and_present_token_poll_fields_are_rejected() {
    let malformed = [
        r#"{"error":null,"access_token":"token","token_type":"bearer","scope":"read:user"}"#,
        r#"{"error":"authorization_pending","access_token":null}"#,
        r#"{"access_token":null,"token_type":"bearer","scope":"read:user"}"#,
        r#"{"access_token":"token","token_type":null,"scope":"read:user"}"#,
        r#"{"access_token":"token","token_type":"bearer","scope":null}"#,
    ];

    for body in malformed {
        let (client, server) = client_with_response("200 OK", body.to_string()).await;
        let result = client.poll_access_token(DEVICE_CODE).await;
        server.await.unwrap();
        assert_safe_error(
            result.unwrap_err(),
            GitHubDeviceFlowErrorKind::MalformedResponse,
            &[body, DEVICE_CODE, ACCESS_TOKEN],
        );
    }
}

#[tokio::test]
async fn whitespace_and_invalid_token_metadata_are_rejected() {
    let malformed = [
        r#"{"access_token":"   ","token_type":"bearer","scope":"read:user"}"#,
        r#"{"access_token":"token","token_type":" \t ","scope":"read:user"}"#,
        r#"{"access_token":"token","token_type":"bearer","scope":" \n 	"}"#,
        r#"{"access_token":"token","token_type":"mac","scope":"read:user"}"#,
    ];

    for body in malformed {
        let (client, server) = client_with_response("200 OK", body.to_string()).await;
        let result = client.poll_access_token(DEVICE_CODE).await;
        server.await.unwrap();
        assert_safe_error(
            result.unwrap_err(),
            GitHubDeviceFlowErrorKind::MalformedResponse,
            &[body, DEVICE_CODE, ACCESS_TOKEN],
        );
    }
}

#[tokio::test]
async fn bearer_token_type_is_accepted_case_insensitively() {
    let body = r#"{"access_token":"token","token_type":"BeArEr","scope":"read:user, user:email"}"#;
    let (client, server) = client_with_response("200 OK", body.to_string()).await;

    let result = client.poll_access_token(DEVICE_CODE).await;
    server.await.unwrap();

    let GitHubDeviceTokenPoll::Authorized(token) = result.unwrap() else {
        panic!("expected an authorized token response");
    };
    assert_eq!(token.token_type, "BeArEr");
    assert_eq!(token.scope, "read:user, user:email");
}

#[tokio::test]
async fn surrounding_whitespace_in_required_success_strings_is_rejected() {
    let malformed_device_codes = [
        r#"{"device_code":" device ","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#,
        r#"{"device_code":"device","user_code":" ABCD-EFGH ","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#,
        r#"{"device_code":"device","user_code":"ABCD-EFGH","verification_uri":" https://github.com/login/device ","expires_in":900,"interval":5}"#,
    ];
    for body in malformed_device_codes {
        let (client, server) = client_with_response("200 OK", body.to_string()).await;
        let result = client.request_device_code().await;
        server.await.unwrap();
        assert_safe_error(
            result.unwrap_err(),
            GitHubDeviceFlowErrorKind::MalformedResponse,
            &[body, DEVICE_CODE, ACCESS_TOKEN],
        );
    }

    let malformed_tokens = [
        r#"{"access_token":" token ","token_type":"bearer","scope":"read:user"}"#,
        r#"{"access_token":"token","token_type":" BeArEr ","scope":"read:user"}"#,
        r#"{"access_token":"token","token_type":"bearer","scope":" read:user "}"#,
    ];
    for body in malformed_tokens {
        let (client, server) = client_with_response("200 OK", body.to_string()).await;
        let result = client.poll_access_token(DEVICE_CODE).await;
        server.await.unwrap();
        assert_safe_error(
            result.unwrap_err(),
            GitHubDeviceFlowErrorKind::MalformedResponse,
            &[body, DEVICE_CODE, ACCESS_TOKEN],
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
async fn device_code_http_400_maps_device_flow_disabled() {
    let raw_body = r#"{"error":"device_flow_disabled","error_description":"sensitive detail"}"#;
    let (client, server) = client_with_response("400 Bad Request", raw_body.to_string()).await;

    let result = client.request_device_code().await;
    server.await.unwrap();

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::DeviceFlowDisabled,
        &[raw_body, "sensitive detail", DEVICE_CODE, ACCESS_TOKEN],
    );
}

#[tokio::test]
async fn device_code_http_400_maps_incorrect_client_credentials() {
    let raw_body =
        r#"{"error":"incorrect_client_credentials","error_description":"sensitive detail"}"#;
    let (client, server) = client_with_response("400 Bad Request", raw_body.to_string()).await;

    let result = client.request_device_code().await;
    server.await.unwrap();

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::InvalidClient,
        &[raw_body, "sensitive detail", DEVICE_CODE, ACCESS_TOKEN],
    );
}

#[tokio::test]
async fn device_code_unknown_http_400_remains_safe_http_error() {
    let raw_body = r#"{"error":"unexpected_error","error_description":"sensitive detail"}"#;
    let (client, server) = client_with_response("400 Bad Request", raw_body.to_string()).await;

    let result = client.request_device_code().await;
    server.await.unwrap();

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::Http,
        &[raw_body, "sensitive detail", DEVICE_CODE, ACCESS_TOKEN],
    );
}

#[tokio::test]
async fn transport_failure_returns_safe_transport_error() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let url = Url::parse(&format!("http://{address}/oauth")).unwrap();
    let client = GitHubOAuthClient::with_endpoint_urls(CLIENT_ID.to_string(), url.clone(), url);
    let server = tokio::spawn(async move {
        let (mut socket, request) = accept_request(&listener).await;
        socket.shutdown().await.unwrap();
        request
    });

    let result = client.poll_access_token(DEVICE_CODE).await;
    server.await.unwrap();

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::Transport,
        &[DEVICE_CODE, ACCESS_TOKEN],
    );
}

#[tokio::test]
async fn response_exactly_64_kib_is_not_classified_as_too_large() {
    let raw_body = "x".repeat(MAX_RESPONSE_BYTES);
    let (client, server) = client_with_response("200 OK", raw_body.clone()).await;

    let result = client.poll_access_token(DEVICE_CODE).await;
    server.await.unwrap();

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::MalformedResponse,
        &[&raw_body, DEVICE_CODE, ACCESS_TOKEN],
    );
}

#[tokio::test]
async fn response_larger_than_64_kib_is_rejected_without_exposing_body() {
    let raw_body = format!("{ACCESS_TOKEN}{}", "x".repeat(MAX_RESPONSE_BYTES));
    let (client, server) = client_with_response("200 OK", raw_body.clone()).await;

    let result = client.poll_access_token(DEVICE_CODE).await;
    server.await.unwrap();

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::ResponseTooLarge,
        &[&raw_body, DEVICE_CODE, ACCESS_TOKEN],
    );
}

#[tokio::test]
async fn declared_oversized_content_length_is_rejected_before_body_arrives() {
    let response = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        MAX_RESPONSE_BYTES + 1
    )
    .into_bytes();
    let (client, server) = client_with_raw_response(response, Duration::from_secs(1)).await;

    let result = timeout(
        Duration::from_millis(300),
        client.poll_access_token(DEVICE_CODE),
    )
    .await;
    server.await.unwrap();

    assert_safe_error(
        result
            .expect("declared oversized response should be rejected before reading its body")
            .unwrap_err(),
        GitHubDeviceFlowErrorKind::ResponseTooLarge,
        &[DEVICE_CODE, ACCESS_TOKEN],
    );
}

#[tokio::test]
async fn chunked_unknown_length_overflow_is_rejected() {
    let body = "x".repeat(MAX_RESPONSE_BYTES + 1);
    let response = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n{:X}\r\n{body}\r\n0\r\n\r\n",
        body.len()
    )
    .into_bytes();
    let (client, server) = client_with_raw_response(response, Duration::ZERO).await;

    let result = client.poll_access_token(DEVICE_CODE).await;
    server.await.unwrap();

    assert_safe_error(
        result.unwrap_err(),
        GitHubDeviceFlowErrorKind::ResponseTooLarge,
        &[DEVICE_CODE, ACCESS_TOKEN],
    );
}

#[tokio::test]
async fn temporary_and_permanent_redirects_are_not_followed() {
    for status in ["307 Temporary Redirect", "308 Permanent Redirect"] {
        let target_listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let target_address = target_listener.local_addr().unwrap();
        let target_url = format!("http://{target_address}/redirect-target");
        let target_server = tokio::spawn(async move {
            match timeout(Duration::from_millis(500), target_listener.accept()).await {
                Ok(Ok((mut socket, _))) => {
                    let _request = read_request(&mut socket).await;
                    let body = r#"{"error":"authorization_pending"}"#;
                    let response = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    socket.write_all(response.as_bytes()).await.unwrap();
                    true
                }
                Ok(Err(error)) => panic!("redirect target accept failed: {error}"),
                Err(_) => false,
            }
        });
        let response = format!(
            "HTTP/1.1 {status}\r\nlocation: {target_url}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        )
        .into_bytes();
        let (client, redirect_server) = client_with_raw_response(response, Duration::ZERO).await;

        let result = client.poll_access_token(DEVICE_CODE).await;
        redirect_server.await.unwrap();
        let target_contacted = target_server.await.unwrap();

        assert_safe_error(
            result.unwrap_err(),
            GitHubDeviceFlowErrorKind::Http,
            &[DEVICE_CODE, ACCESS_TOKEN],
        );
        assert!(!target_contacted, "client followed {status}");
    }
}

fn request_form(request: &reqwest::Request) -> Vec<(String, String)> {
    decoded_form(request.body().unwrap().as_bytes().unwrap())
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
        assert_eq!(
            matching.len(),
            1,
            "expected exactly one {expected_name} form field"
        );
        assert_eq!(matching[0].1, *expected_value);
    }
}

fn assert_forbidden_fields_absent(form: &[(String, String)]) {
    for forbidden in [
        "client_secret",
        "redirect_uri",
        "code",
        "code_verifier",
        "code_challenge",
    ] {
        assert!(
            !form.iter().any(|(name, _)| name == forbidden),
            "found forbidden {forbidden}"
        );
    }
}

async fn assert_poll_error(error_name: &str, expected_kind: GitHubDeviceFlowErrorKind) {
    let body = format!(
        r#"{{"error":"{error_name}","error_description":"raw oauth detail {DEVICE_CODE} {ACCESS_TOKEN}"}}"#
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
    fn assert_std_error(_: &(dyn std::error::Error + 'static)) {}

    assert_eq!(error.kind(), expected_kind);
    assert_std_error(&error);
    assert_eq!(error.to_string(), error.safe_message());
    let rendered = format!("{} {error:?} {error}", error.safe_message());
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
) -> (GitHubOAuthClient, JoinHandle<CapturedRequest>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let url = Url::parse(&format!("http://{address}/oauth")).unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, request) = accept_request(&listener).await;
        socket.write_all(&response).await.unwrap();
        if !hold_after_write.is_zero() {
            tokio::time::sleep(hold_after_write).await;
        }
        request
    });
    (
        GitHubOAuthClient::with_endpoint_urls(CLIENT_ID.to_string(), url.clone(), url),
        server,
    )
}

async fn accept_request(listener: &TcpListener) -> (TcpStream, CapturedRequest) {
    let (mut socket, _) = timeout(TEST_IO_TIMEOUT, listener.accept())
        .await
        .expect("timed out waiting for OAuth client request")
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
        let read = timeout(TEST_IO_TIMEOUT, socket.read(&mut chunk))
            .await
            .expect("timed out reading OAuth request body")
            .unwrap();
        assert!(read > 0, "client closed before sending the request body");
        request.extend_from_slice(&chunk[..read]);
    }

    CapturedRequest {
        request_line,
        headers,
        body: request[header_end..header_end + content_length].to_vec(),
    }
}
