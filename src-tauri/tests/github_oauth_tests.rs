use startools_lib::github::GitHubOAuthClient;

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
    assert!(pairs.contains(&("scope".to_string(), "read:user user:email repo".to_string())));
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
