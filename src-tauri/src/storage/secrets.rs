use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use crate::error::{AppError, AppResult};

const KEYRING_SERVICE: &str = "startools";

pub trait SecretStore: Send + Sync {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()>;
    fn get_secret(&self, key: &str) -> AppResult<Option<String>>;
    fn delete_secret(&self, key: &str) -> AppResult<()>;

    fn get(&self, key: &str) -> AppResult<Option<String>> {
        self.get_secret(key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKind {
    GithubClientSecret,
    GithubToken,
    ChatApiKey,
    EmbeddingApiKey,
}

impl SecretKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GithubClientSecret => "github_client_secret",
            Self::GithubToken => "github_token",
            Self::ChatApiKey => "chat_api_key",
            Self::EmbeddingApiKey => "embedding_api_key",
        }
    }
}

pub fn secret_key_for(account_id: Option<i64>, kind: &str) -> String {
    match account_id {
        Some(account_id) => format!("startools:account:{account_id}:{kind}"),
        None => format!("startools:controller:{kind}"),
    }
}

pub fn controller_secret_key(kind: SecretKind) -> String {
    secret_key_for(None, kind.as_str())
}

pub fn account_secret_key(account_id: i64, kind: SecretKind) -> String {
    secret_key_for(Some(account_id), kind.as_str())
}

pub struct KeyringSecretStore;

impl KeyringSecretStore {
    pub fn new() -> Self {
        Self
    }

    fn entry(key: &str) -> AppResult<keyring::Entry> {
        keyring::Entry::new(KEYRING_SERVICE, key)
            .map_err(|err| AppError::Storage(format!("open secret storage entry {key}: {err}")))
    }
}

impl Default for KeyringSecretStore {
    fn default() -> Self {
        Self::new()
    }
}

impl SecretStore for KeyringSecretStore {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
        Self::entry(key)?
            .set_password(value)
            .map_err(|err| AppError::Storage(format!("store secret {key}: {err}")))
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        match Self::entry(key)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(AppError::Storage(format!("load secret {key}: {err}"))),
        }
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        match Self::entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(AppError::Storage(format!("delete secret {key}: {err}"))),
        }
    }
}

#[derive(Debug, Default)]
pub struct InMemorySecretStore {
    values: Mutex<HashMap<String, String>>,
}

impl InMemorySecretStore {
    pub fn shared() -> Arc<Self> {
        Arc::new(Self::default())
    }
}

impl SecretStore for InMemorySecretStore {
    fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
        self.values
            .lock()
            .expect("in-memory secret store lock poisoned")
            .insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        Ok(self
            .values
            .lock()
            .expect("in-memory secret store lock poisoned")
            .get(key)
            .cloned())
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        self.values
            .lock()
            .expect("in-memory secret store lock poisoned")
            .remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::secret_key_for;

    #[test]
    fn secret_store_keys_are_scoped_by_account_and_kind() {
        assert_eq!(
            secret_key_for(None, "chat_api_key"),
            "startools:controller:chat_api_key"
        );
        assert_eq!(
            secret_key_for(Some(42), "github_token"),
            "startools:account:42:github_token"
        );
        assert_ne!(
            secret_key_for(None, "github_token"),
            secret_key_for(Some(42), "github_token")
        );
        assert_ne!(
            secret_key_for(Some(42), "github_token"),
            secret_key_for(Some(7), "github_token")
        );
        assert_ne!(
            secret_key_for(None, "chat_api_key"),
            secret_key_for(None, "embedding_api_key")
        );
    }
}
