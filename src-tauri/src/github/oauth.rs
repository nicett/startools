use reqwest::header::ACCEPT;
use serde::Deserialize;
use url::Url;

use crate::http_client::{
    build_bounded_http_client, DEFAULT_CONNECT_TIMEOUT, OAUTH_REQUEST_TIMEOUT,
};

use super::{
    GitHubAccessToken, GitHubDeviceCode, GitHubDeviceFlowError, GitHubDeviceFlowErrorKind,
    GitHubDeviceTokenPoll,
};

const DEFAULT_DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const DEFAULT_ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const MAX_OAUTH_RESPONSE_BYTES: usize = 64 * 1024;

const TRANSPORT_MESSAGE: &str = "Could not connect to GitHub";
const HTTP_MESSAGE: &str = "GitHub returned an unsuccessful response";
const RESPONSE_TOO_LARGE_MESSAGE: &str = "GitHub returned an oversized response";
const MALFORMED_RESPONSE_MESSAGE: &str = "GitHub returned an invalid response";

#[derive(Debug, Clone)]
pub struct GitHubOAuthClient {
    client_id: String,
    device_code_url: Url,
    access_token_url: Url,
    http: reqwest::Client,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum GitHubDeviceTokenWireResponse {
    Error { error: String },
    Success(GitHubAccessToken),
}

impl GitHubOAuthClient {
    pub fn new(client_id: String) -> Self {
        Self::with_endpoint_urls(
            client_id,
            Url::parse(DEFAULT_DEVICE_CODE_URL).expect("default GitHub device-code URL is valid"),
            Url::parse(DEFAULT_ACCESS_TOKEN_URL).expect("default GitHub access-token URL is valid"),
        )
    }

    #[doc(hidden)]
    pub fn with_endpoint_urls(
        client_id: String,
        device_code_url: Url,
        access_token_url: Url,
    ) -> Self {
        Self {
            client_id,
            device_code_url,
            access_token_url,
            http: oauth_http_client(),
        }
    }

    pub fn device_code_request(&self) -> Result<reqwest::Request, GitHubDeviceFlowError> {
        self.http
            .post(self.device_code_url.clone())
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("scope", "read:user user:email"),
            ])
            .build()
            .map_err(|_| transport_error())
    }

    pub fn token_poll_request(
        &self,
        device_code: &str,
    ) -> Result<reqwest::Request, GitHubDeviceFlowError> {
        self.http
            .post(self.access_token_url.clone())
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("device_code", device_code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .build()
            .map_err(|_| transport_error())
    }

    pub async fn request_device_code(&self) -> Result<GitHubDeviceCode, GitHubDeviceFlowError> {
        let response = self
            .http
            .execute(self.device_code_request()?)
            .await
            .map_err(|_| transport_error())?;
        let body = read_success_response(response).await?;
        let device_code = serde_json::from_slice::<GitHubDeviceCode>(&body)
            .map_err(|_| malformed_response_error())?;

        if device_code.device_code.is_empty()
            || device_code.user_code.is_empty()
            || device_code.verification_uri.is_empty()
            || device_code.expires_in == 0
        {
            return Err(malformed_response_error());
        }

        Ok(device_code)
    }

    pub async fn poll_access_token(
        &self,
        device_code: &str,
    ) -> Result<GitHubDeviceTokenPoll, GitHubDeviceFlowError> {
        let response = self
            .http
            .execute(self.token_poll_request(device_code)?)
            .await
            .map_err(|_| transport_error())?;
        let body = read_success_response(response).await?;
        let wire_response = serde_json::from_slice::<GitHubDeviceTokenWireResponse>(&body)
            .map_err(|_| malformed_response_error())?;

        match wire_response {
            GitHubDeviceTokenWireResponse::Success(token) if !token.access_token.is_empty() => {
                Ok(GitHubDeviceTokenPoll::Authorized(token))
            }
            GitHubDeviceTokenWireResponse::Success(_) => Err(malformed_response_error()),
            GitHubDeviceTokenWireResponse::Error { error } => map_oauth_error(&error),
        }
    }
}

async fn read_success_response(
    mut response: reqwest::Response,
) -> Result<Vec<u8>, GitHubDeviceFlowError> {
    if !response.status().is_success() {
        return Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::Http,
            HTTP_MESSAGE,
        ));
    }

    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| transport_error())? {
        if chunk.len() > MAX_OAUTH_RESPONSE_BYTES.saturating_sub(body.len()) {
            return Err(GitHubDeviceFlowError::new(
                GitHubDeviceFlowErrorKind::ResponseTooLarge,
                RESPONSE_TOO_LARGE_MESSAGE,
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn map_oauth_error(error: &str) -> Result<GitHubDeviceTokenPoll, GitHubDeviceFlowError> {
    match error {
        "authorization_pending" => Ok(GitHubDeviceTokenPoll::Pending),
        "slow_down" => Ok(GitHubDeviceTokenPoll::SlowDown),
        "expired_token" => Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::Expired,
            "GitHub device authorization expired",
        )),
        "access_denied" => Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::AccessDenied,
            "GitHub device authorization was denied",
        )),
        "device_flow_disabled" => Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::DeviceFlowDisabled,
            "GitHub Device Flow is disabled for this OAuth application",
        )),
        "incorrect_client_credentials" => Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::InvalidClient,
            "GitHub OAuth client ID is invalid",
        )),
        _ => Err(malformed_response_error()),
    }
}

fn oauth_http_client() -> reqwest::Client {
    build_bounded_http_client(None, DEFAULT_CONNECT_TIMEOUT, OAUTH_REQUEST_TIMEOUT)
        .expect("bounded GitHub OAuth HTTP client configuration is valid")
}

fn transport_error() -> GitHubDeviceFlowError {
    GitHubDeviceFlowError::new(GitHubDeviceFlowErrorKind::Transport, TRANSPORT_MESSAGE)
}

fn malformed_response_error() -> GitHubDeviceFlowError {
    GitHubDeviceFlowError::new(
        GitHubDeviceFlowErrorKind::MalformedResponse,
        MALFORMED_RESPONSE_MESSAGE,
    )
}
