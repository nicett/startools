use startools_lib::github::GitHubOAuthClient;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use url::Url;

#[test]
fn authorize_url_includes_pkce_state_redirect_and_scope() {
    let client = GitHubOAuthClient::new(
        "Iv1.local".to_string(),
        "ghs_local".to_string(),
        "http://127.0.0.1:38081/github/oauth/callback".to_string(),
    );

    let url = client.authorize_url("state-123", "challenge-456").unwrap();
    let pairs = url.query_pairs().into_owned().collect::<Vec<_>>();

    assert_eq!(
        url.as_str().split('?').next().unwrap(),
        "https://github.com/login/oauth/authorize"
    );
    assert!(pairs.contains(&("client_id".to_string(), "Iv1.local".to_string())));
    assert!(pairs.contains(&(
        "redirect_uri".to_string(),
        "http://127.0.0.1:38081/github/oauth/callback".to_string()
    )));
    assert!(pairs.contains(&("state".to_string(), "state-123".to_string())));
    assert!(pairs.contains(&("code_challenge".to_string(), "challenge-456".to_string())));
    assert!(pairs.contains(&("code_challenge_method".to_string(), "S256".to_string())));
    assert!(pairs.contains(&("scope".to_string(), "read:user user:email".to_string())));
}

#[test]
fn exchange_request_includes_client_secret_and_code_verifier() {
    let client = GitHubOAuthClient::new(
        "Iv1.local".to_string(),
        "ghs_local".to_string(),
        "http://127.0.0.1:38081/github/oauth/callback".to_string(),
    );

    let request = client.exchange_request("code-123", "verifier-456").unwrap();
    let body = request.body().unwrap().as_bytes().unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();

    assert_eq!(
        request.url().as_str(),
        "https://github.com/login/oauth/access_token"
    );
    assert_eq!(
        request.headers().get("accept").unwrap().to_str().unwrap(),
        "application/json"
    );
    assert!(body.contains("client_id=Iv1.local"));
    assert!(body.contains("client_secret=ghs_local"));
    assert!(body.contains("code=code-123"));
    assert!(
        body.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A38081%2Fgithub%2Foauth%2Fcallback")
    );
    assert!(body.contains("code_verifier=verifier-456"));
}

#[tokio::test]
async fn exchange_code_posts_form_and_parses_json_token_response() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let token_url = Url::parse(&format!("http://{address}/login/oauth/access_token")).unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        let header_end = loop {
            let mut chunk = [0_u8; 1024];
            let read = socket.read(&mut chunk).await.unwrap();
            assert!(read > 0, "client closed connection before sending request");
            request.extend_from_slice(&chunk[..read]);
            if let Some(index) = request.windows(4).position(|window| window == b"\r\n\r\n") {
                break index + 4;
            }
        };
        let headers = String::from_utf8(request[..header_end].to_vec()).unwrap();
        let content_length = headers
            .lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("content-length: ")
                    .and_then(|value| value.trim().parse::<usize>().ok())
            })
            .unwrap();
        while request.len() < header_end + content_length {
            let mut chunk = [0_u8; 1024];
            let read = socket.read(&mut chunk).await.unwrap();
            assert!(
                read > 0,
                "client closed connection before sending full body"
            );
            request.extend_from_slice(&chunk[..read]);
        }

        let request_text = String::from_utf8(request).unwrap();
        let request_lower = request_text.to_ascii_lowercase();
        assert!(request_text.starts_with("POST /login/oauth/access_token HTTP/1.1"));
        assert!(request_lower.contains("\r\naccept: application/json\r\n"));
        assert!(request_text.contains("client_id=Iv1.local"));
        assert!(request_text.contains("client_secret=ghs_local"));
        assert!(request_text.contains("code=code-123"));
        assert!(request_text
            .contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A49152%2Fgithub%2Foauth%2Fcallback"));
        assert!(request_text.contains("code_verifier=verifier-456"));

        let body =
            r#"{"access_token":"gho_test","token_type":"bearer","scope":"read:user,user:email"}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(response.as_bytes()).await.unwrap();
    });

    let client = GitHubOAuthClient::with_endpoint_urls(
        "Iv1.local".to_string(),
        "ghs_local".to_string(),
        "http://127.0.0.1:49152/github/oauth/callback".to_string(),
        Url::parse("http://127.0.0.1/login/oauth/authorize").unwrap(),
        token_url,
    );
    let token = client
        .exchange_code("code-123", "verifier-456")
        .await
        .unwrap();

    assert_eq!(token.access_token, "gho_test");
    assert_eq!(token.token_type, "bearer");
    assert_eq!(token.scope, "read:user,user:email");
    server.await.unwrap();
}
