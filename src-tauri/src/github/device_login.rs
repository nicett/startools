use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};
use tokio::time::Instant;
use url::Url;

use uuid::Uuid;

use super::{GitHubDeviceCode, GitHubDeviceFlowError, GitHubDeviceFlowErrorKind};

const MINIMUM_POLL_INTERVAL_SECONDS: u64 = 5;
const SLOW_DOWN_INCREMENT_SECONDS: u64 = 5;
const MALFORMED_RESPONSE_MESSAGE: &str = "GitHub returned an invalid response";

pub struct PendingGitHubLogin {
    pub session_id: String,
    #[allow(dead_code)]
    pub(crate) device_code: String,
    pub user_code: String,
    pub verification_uri: Url,
    pub expires_at: Instant,
    pub expires_at_ts: i64,
    poll_interval_seconds: AtomicU64,
    cancelled: AtomicBool,
}

impl PendingGitHubLogin {
    pub fn from_device_code(
        code: GitHubDeviceCode,
        verification_uri: Url,
    ) -> Result<Arc<Self>, GitHubDeviceFlowError> {
        let expiry = checked_expiry(code.expires_in)?;
        let expires_at = Instant::now()
            .checked_add(expiry)
            .ok_or_else(malformed_response_error)?;
        let unix_now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| malformed_response_error())?;
        let unix_now_seconds =
            i64::try_from(unix_now.as_secs()).map_err(|_| malformed_response_error())?;
        let expiry_seconds =
            i64::try_from(code.expires_in).map_err(|_| malformed_response_error())?;
        let expires_at_ts = unix_now_seconds
            .checked_add(expiry_seconds)
            .ok_or_else(malformed_response_error)?;

        Ok(Arc::new(Self {
            session_id: Uuid::new_v4().simple().to_string(),
            device_code: code.device_code,
            user_code: code.user_code,
            verification_uri,
            expires_at,
            expires_at_ts,
            poll_interval_seconds: AtomicU64::new(code.interval.max(MINIMUM_POLL_INTERVAL_SECONDS)),
            cancelled: AtomicBool::new(false),
        }))
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.expires_at
    }

    pub fn poll_interval(&self) -> Duration {
        Duration::from_secs(self.poll_interval_seconds.load(Ordering::Acquire))
    }

    pub fn increase_poll_interval_for_slow_down(&self) {
        let _ = self.poll_interval_seconds.fetch_update(
            Ordering::AcqRel,
            Ordering::Acquire,
            |seconds| Some(seconds.saturating_add(SLOW_DOWN_INCREMENT_SECONDS)),
        );
    }
}

fn checked_expiry(expires_in: u64) -> Result<Duration, GitHubDeviceFlowError> {
    if expires_in == 0 {
        return Err(malformed_response_error());
    }

    Ok(Duration::from_secs(expires_in))
}

fn malformed_response_error() -> GitHubDeviceFlowError {
    GitHubDeviceFlowError::new(
        GitHubDeviceFlowErrorKind::MalformedResponse,
        MALFORMED_RESPONSE_MESSAGE,
    )
}

#[derive(Clone, Default)]
pub struct GitHubDeviceLoginStore {
    start_gate: Arc<AsyncMutex<()>>,
    pending: Arc<Mutex<Option<Arc<PendingGitHubLogin>>>>,
}

impl GitHubDeviceLoginStore {
    pub async fn lock_start(&self) -> OwnedMutexGuard<()> {
        self.start_gate.clone().lock_owned().await
    }

    pub fn active(&self) -> Option<Arc<PendingGitHubLogin>> {
        let mut pending = self.pending.lock();
        if pending
            .as_ref()
            .is_some_and(|login| login.is_cancelled() || login.is_expired())
        {
            pending.take();
        }
        pending.clone()
    }

    pub fn install(&self, pending: Arc<PendingGitHubLogin>) {
        *self.pending.lock() = Some(pending);
    }

    pub fn get(&self, session_id: &str) -> Option<Arc<PendingGitHubLogin>> {
        self.active().filter(|login| login.session_id == session_id)
    }

    pub fn remove(&self, session_id: &str) -> bool {
        let mut pending = self.pending.lock();
        if pending
            .as_ref()
            .is_some_and(|login| login.session_id == session_id)
        {
            pending.take();
            return true;
        }
        false
    }

    pub fn cancel(&self, session_id: &str) -> bool {
        let mut pending = self.pending.lock();
        if let Some(login) = pending
            .as_ref()
            .filter(|login| login.session_id == session_id)
        {
            login.cancel();
            pending.take();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicBool, AtomicU64},
        Arc,
    };
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use tokio::time::Instant;
    use url::Url;

    use super::{GitHubDeviceLoginStore, PendingGitHubLogin};
    use crate::github::{GitHubDeviceCode, GitHubDeviceFlowErrorKind};

    fn pending_with(
        session_id: &str,
        expires_at: Instant,
        poll_interval: Duration,
    ) -> Arc<PendingGitHubLogin> {
        Arc::new(PendingGitHubLogin {
            session_id: session_id.to_owned(),
            device_code: "memory-only-device-code".to_owned(),
            user_code: "ABCD-1234".to_owned(),
            verification_uri: Url::parse("https://github.com/login/device").unwrap(),
            expires_at,
            expires_at_ts: 1,
            poll_interval_seconds: AtomicU64::new(poll_interval.as_secs()),
            cancelled: AtomicBool::new(false),
        })
    }

    fn live_pending(session_id: &str) -> Arc<PendingGitHubLogin> {
        pending_with(
            session_id,
            Instant::now() + Duration::from_secs(300),
            Duration::from_secs(5),
        )
    }

    fn device_code(expires_in: u64, interval: u64) -> GitHubDeviceCode {
        GitHubDeviceCode {
            device_code: "secret-device-code".to_owned(),
            user_code: "WXYZ-9876".to_owned(),
            verification_uri: "https://github.com/login/device".to_owned(),
            expires_in,
            interval,
        }
    }

    fn verification_uri() -> Url {
        Url::parse("https://github.com/login/device").unwrap()
    }

    #[test]
    fn github_device_login_active_returns_live_installed_session() {
        let store = GitHubDeviceLoginStore::default();
        let pending = live_pending("opaque-session-id");

        store.install(pending.clone());

        assert!(Arc::ptr_eq(&store.active().unwrap(), &pending));
    }

    #[test]
    fn github_device_login_active_removes_cancelled_and_expired_sessions() {
        let cancelled_store = GitHubDeviceLoginStore::default();
        let cancelled = live_pending("cancelled-session");
        cancelled_store.install(cancelled.clone());
        cancelled.cancel();

        assert!(cancelled_store.active().is_none());
        assert!(!cancelled_store.remove("cancelled-session"));

        let expired_store = GitHubDeviceLoginStore::default();
        let expired = pending_with(
            "expired-session",
            Instant::now() - Duration::from_secs(1),
            Duration::from_secs(5),
        );
        expired_store.install(expired);

        assert!(expired_store.active().is_none());
        assert!(!expired_store.remove("expired-session"));
    }

    #[test]
    fn github_device_login_get_remove_and_cancel_require_exact_opaque_id() {
        let remove_store = GitHubDeviceLoginStore::default();
        let removable = live_pending("0123456789abcdef");
        remove_store.install(removable.clone());

        assert!(remove_store.get("01234567").is_none());
        assert!(!remove_store.remove("01234567"));
        assert!(Arc::ptr_eq(
            &remove_store.get("0123456789abcdef").unwrap(),
            &removable
        ));
        assert!(remove_store.remove("0123456789abcdef"));

        let cancel_store = GitHubDeviceLoginStore::default();
        let cancellable = live_pending("fedcba9876543210");
        cancel_store.install(cancellable.clone());

        assert!(!cancel_store.cancel("fedcba98"));
        assert!(!cancellable.is_cancelled());
        assert!(Arc::ptr_eq(
            &cancel_store.get("fedcba9876543210").unwrap(),
            &cancellable
        ));
        assert!(cancel_store.cancel("fedcba9876543210"));
    }

    #[test]
    fn github_device_login_cancel_is_idempotent_and_visible_after_removal() {
        let store = GitHubDeviceLoginStore::default();
        let pending = live_pending("completion-observer-session");
        let completion_observer = pending.clone();
        store.install(pending);

        assert!(store.cancel("completion-observer-session"));
        assert!(completion_observer.is_cancelled());
        assert!(store.active().is_none());
        assert!(!store.cancel("completion-observer-session"));
        assert!(completion_observer.is_cancelled());
    }

    #[tokio::test]
    async fn github_device_login_second_start_waits_for_owned_guard_drop() {
        let store = GitHubDeviceLoginStore::default();
        let first_guard = store.lock_start().await;
        let waiting_store = store.clone();
        let mut second = tokio::spawn(async move { waiting_store.lock_start().await });

        assert!(tokio::time::timeout(Duration::from_millis(25), &mut second)
            .await
            .is_err());

        drop(first_guard);
        let second_guard = tokio::time::timeout(Duration::from_millis(100), second)
            .await
            .expect("start gate should unlock after the owned guard drops")
            .expect("start gate waiter should not panic");
        drop(second_guard);
    }

    #[test]
    fn github_device_login_constructor_rejects_impossible_expiry_without_input_values() {
        for expires_in in [0, u64::MAX] {
            let result = PendingGitHubLogin::from_device_code(
                device_code(expires_in, 5),
                verification_uri(),
            );
            let error = match result {
                Ok(_) => panic!("impossible expiry must be rejected"),
                Err(error) => error,
            };

            assert_eq!(error.kind(), GitHubDeviceFlowErrorKind::MalformedResponse);
            assert!(!error.to_string().contains(&expires_in.to_string()));
            assert!(!error.to_string().contains("secret-device-code"));
        }
    }

    #[test]
    fn github_device_login_constructor_computes_expiry_and_clamps_poll_interval() {
        let monotonic_before = Instant::now();
        let unix_before = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        let pending =
            PendingGitHubLogin::from_device_code(device_code(60, 1), verification_uri()).unwrap();

        let monotonic_after = Instant::now();
        let unix_after = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!(pending.session_id.len() == 32);
        assert!(pending
            .session_id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit()));
        assert_eq!(pending.device_code, "secret-device-code");
        assert!(pending.expires_at >= monotonic_before + Duration::from_secs(60));
        assert!(pending.expires_at <= monotonic_after + Duration::from_secs(60));
        assert!(pending.expires_at_ts >= i64::try_from(unix_before + 60).unwrap());
        assert!(pending.expires_at_ts <= i64::try_from(unix_after + 60).unwrap());
        assert_eq!(pending.poll_interval(), Duration::from_secs(5));
    }

    #[test]
    fn github_device_login_slow_down_updates_shared_poll_interval() {
        let pending =
            PendingGitHubLogin::from_device_code(device_code(60, 7), verification_uri()).unwrap();
        let observer = pending.clone();

        pending.increase_poll_interval_for_slow_down();

        assert_eq!(pending.poll_interval(), Duration::from_secs(12));
        assert_eq!(observer.poll_interval(), Duration::from_secs(12));
    }
}
