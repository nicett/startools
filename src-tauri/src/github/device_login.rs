use std::sync::{
    atomic::{AtomicU64, AtomicU8, Ordering},
    Arc,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use tokio::sync::{Mutex as AsyncMutex, Notify, OwnedMutexGuard};
use tokio::time::Instant;
use url::Url;

use uuid::Uuid;

use super::{GitHubDeviceCode, GitHubDeviceFlowError, GitHubDeviceFlowErrorKind};

const MINIMUM_POLL_INTERVAL_SECONDS: u64 = 5;
const SLOW_DOWN_INCREMENT_SECONDS: u64 = 5;
const MALFORMED_RESPONSE_MESSAGE: &str = "GitHub returned an invalid response";
const LIFECYCLE_ACTIVE: u8 = 0;
const LIFECYCLE_COMPLETING: u8 = 1;
const LIFECYCLE_CANCELLED: u8 = 2;
const LIFECYCLE_COMPLETED: u8 = 3;
const LIFECYCLE_EXPIRED: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum GitHubPollWaitOutcome {
    Ready,
    Cancelled,
    Expired,
}

pub struct PendingGitHubLogin {
    pub session_id: String,
    #[allow(dead_code)]
    pub(crate) device_code: String,
    pub user_code: String,
    pub verification_uri: Url,
    pub expires_at: Instant,
    pub expires_at_ts: i64,
    poll_interval_seconds: AtomicU64,
    lifecycle: AtomicU8,
    lifecycle_changed: Notify,
}

impl PendingGitHubLogin {
    pub fn from_device_code(
        code: GitHubDeviceCode,
        verification_uri: Url,
    ) -> Result<Arc<Self>, GitHubDeviceFlowError> {
        let monotonic_now = Instant::now();
        let unix_now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| malformed_response_error())?;
        let unix_now_seconds =
            i64::try_from(unix_now.as_secs()).map_err(|_| malformed_response_error())?;

        Self::from_device_code_at(code, verification_uri, monotonic_now, unix_now_seconds)
    }

    fn from_device_code_at(
        code: GitHubDeviceCode,
        verification_uri: Url,
        monotonic_now: Instant,
        unix_now_seconds: i64,
    ) -> Result<Arc<Self>, GitHubDeviceFlowError> {
        let expiry = checked_expiry(code.expires_in)?;
        let expires_at = monotonic_now
            .checked_add(expiry)
            .ok_or_else(malformed_response_error)?;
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
            lifecycle: AtomicU8::new(LIFECYCLE_ACTIVE),
            lifecycle_changed: Notify::new(),
        }))
    }

    pub(crate) fn try_claim_completion(&self) -> bool {
        if self.is_expired() {
            return false;
        }
        self.lifecycle
            .compare_exchange(
                LIFECYCLE_ACTIVE,
                LIFECYCLE_COMPLETING,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    pub(crate) fn try_finish_completion(&self) -> bool {
        if self.is_expired() {
            return false;
        }
        self.lifecycle
            .compare_exchange(
                LIFECYCLE_COMPLETING,
                LIFECYCLE_COMPLETED,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    pub fn cancel(&self) -> bool {
        let mut lifecycle = self.lifecycle.load(Ordering::Acquire);
        loop {
            if !matches!(lifecycle, LIFECYCLE_ACTIVE | LIFECYCLE_COMPLETING) {
                return false;
            }
            match self.lifecycle.compare_exchange_weak(
                lifecycle,
                LIFECYCLE_CANCELLED,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    self.lifecycle_changed.notify_waiters();
                    return true;
                }
                Err(actual) => lifecycle = actual,
            }
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.lifecycle.load(Ordering::Acquire) == LIFECYCLE_CANCELLED
    }

    pub fn is_expired(&self) -> bool {
        let mut lifecycle = self.lifecycle.load(Ordering::Acquire);
        loop {
            if lifecycle == LIFECYCLE_EXPIRED {
                return true;
            }
            if !matches!(lifecycle, LIFECYCLE_ACTIVE | LIFECYCLE_COMPLETING)
                || Instant::now() < self.expires_at
            {
                return false;
            }
            match self.lifecycle.compare_exchange_weak(
                lifecycle,
                LIFECYCLE_EXPIRED,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    self.lifecycle_changed.notify_waiters();
                    return true;
                }
                Err(actual) => lifecycle = actual,
            }
        }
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

    #[allow(dead_code)]
    pub(crate) async fn wait_for_next_poll(&self) -> GitHubPollWaitOutcome {
        loop {
            let notified = self.lifecycle_changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();

            if self.is_cancelled() {
                return GitHubPollWaitOutcome::Cancelled;
            }
            if self.is_expired() {
                return GitHubPollWaitOutcome::Expired;
            }

            let now = Instant::now();
            let poll_deadline = now
                .checked_add(self.poll_interval())
                .unwrap_or(self.expires_at);
            let wake_at = poll_deadline.min(self.expires_at);

            tokio::select! {
                _ = tokio::time::sleep_until(wake_at) => {
                    if self.is_cancelled() {
                        return GitHubPollWaitOutcome::Cancelled;
                    }
                    if self.is_expired() {
                        return GitHubPollWaitOutcome::Expired;
                    }
                    return GitHubPollWaitOutcome::Ready;
                }
                _ = &mut notified => {}
            }
        }
    }

    fn is_terminal(&self) -> bool {
        self.is_expired();
        matches!(
            self.lifecycle.load(Ordering::Acquire),
            LIFECYCLE_CANCELLED | LIFECYCLE_COMPLETED | LIFECYCLE_EXPIRED
        )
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
        if pending.as_ref().is_some_and(|login| login.is_terminal()) {
            pending.take();
        }
        pending.clone()
    }

    pub fn install(&self, pending: Arc<PendingGitHubLogin>) {
        let mut slot = self.pending.lock();
        if let Some(replaced) = slot.as_ref() {
            replaced.cancel();
        }
        *slot = Some(pending);
    }

    pub fn get(&self, session_id: &str) -> Option<Arc<PendingGitHubLogin>> {
        self.active().filter(|login| login.session_id == session_id)
    }

    pub fn remove(&self, session_id: &str) -> bool {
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

    pub fn cancel(&self, session_id: &str) -> bool {
        let mut pending = self.pending.lock();
        if let Some(login) = pending
            .as_ref()
            .filter(|login| login.session_id == session_id)
        {
            let cancelled = login.cancel();
            pending.take();
            return cancelled;
        }
        false
    }

    pub fn claim_for_completion(&self, session_id: &str) -> Option<Arc<PendingGitHubLogin>> {
        let pending = self.pending.lock();
        let login = pending
            .as_ref()
            .filter(|login| login.session_id == session_id)?;
        login.try_claim_completion().then(|| login.clone())
    }

    pub fn finish_completion(&self, session_id: &str) -> bool {
        let mut pending = self.pending.lock();
        let Some(login) = pending
            .as_ref()
            .filter(|login| login.session_id == session_id)
        else {
            return false;
        };
        if !login.try_finish_completion() {
            return false;
        }
        pending.take();
        true
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicU64, AtomicU8},
        Arc,
    };
    use std::time::Duration;

    use tokio::time::Instant;
    use url::Url;

    use super::{GitHubDeviceLoginStore, PendingGitHubLogin};
    use crate::github::{GitHubDeviceCode, GitHubDeviceFlowErrorKind, GitHubPollWaitOutcome};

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
            lifecycle: AtomicU8::new(super::LIFECYCLE_ACTIVE),
            lifecycle_changed: tokio::sync::Notify::new(),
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

    #[test]
    fn github_device_login_duplicate_completion_claim_only_one_wins() {
        let store = GitHubDeviceLoginStore::default();
        let pending = live_pending("single-completion-session");
        store.install(pending.clone());

        let claimed = store
            .claim_for_completion("single-completion-session")
            .expect("first completion claim should win");

        assert!(Arc::ptr_eq(&claimed, &pending));
        assert!(Arc::ptr_eq(&store.active().unwrap(), &pending));
        assert!(store
            .claim_for_completion("single-completion-session")
            .is_none());
    }

    #[test]
    fn github_device_login_cancel_after_claim_prevents_final_finish() {
        let store = GitHubDeviceLoginStore::default();
        let pending = live_pending("cancel-claimed-session");
        store.install(pending.clone());
        assert!(store
            .claim_for_completion("cancel-claimed-session")
            .is_some());

        assert!(store.cancel("cancel-claimed-session"));
        assert!(pending.is_cancelled());
        assert!(!store.finish_completion("cancel-claimed-session"));
        assert!(store.active().is_none());
    }

    #[test]
    fn github_device_login_final_finish_before_cancel_wins() {
        let store = GitHubDeviceLoginStore::default();
        let pending = live_pending("finished-session");
        store.install(pending.clone());
        assert!(store.claim_for_completion("finished-session").is_some());

        assert!(store.finish_completion("finished-session"));
        assert!(!store.cancel("finished-session"));
        assert!(!pending.is_cancelled());
        assert!(store.active().is_none());
    }

    #[test]
    fn github_device_login_install_invalidates_replaced_session() {
        let store = GitHubDeviceLoginStore::default();
        let replaced = live_pending("replaced-session");
        let replacement = live_pending("replacement-session");
        store.install(replaced.clone());

        store.install(replacement.clone());

        assert!(replaced.is_cancelled());
        assert!(Arc::ptr_eq(&store.active().unwrap(), &replacement));
    }

    #[test]
    fn github_device_login_remove_invalidates_held_session() {
        let store = GitHubDeviceLoginStore::default();
        let pending = live_pending("removed-session");
        store.install(pending.clone());

        assert!(store.remove("removed-session"));

        assert!(pending.is_cancelled());
        assert!(store.active().is_none());
    }

    #[tokio::test]
    async fn github_device_login_second_start_waits_for_owned_guard_drop() {
        let store = GitHubDeviceLoginStore::default();
        let first_guard = store.lock_start().await;
        let waiting_store = store.clone();
        let (attempting_tx, attempting_rx) = tokio::sync::oneshot::channel();
        let (acquired_tx, mut acquired_rx) = tokio::sync::oneshot::channel();
        let second = tokio::spawn(async move {
            attempting_tx.send(()).unwrap();
            let guard = waiting_store.lock_start().await;
            acquired_tx.send(()).unwrap();
            guard
        });
        attempting_rx.await.unwrap();

        assert!(matches!(
            acquired_rx.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Empty)
        ));

        drop(first_guard);
        tokio::time::timeout(Duration::from_secs(5), acquired_rx)
            .await
            .expect("start gate should unlock after the owned guard drops")
            .expect("start gate acquisition signal should be sent");
        let second_guard = second.await.expect("start gate waiter should not panic");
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
    fn github_device_login_constructor_computes_deterministic_expiry_and_clamps_interval() {
        let monotonic_now = Instant::now();
        let unix_now_seconds = 1_700_000_000;

        let pending = PendingGitHubLogin::from_device_code_at(
            device_code(60, 1),
            verification_uri(),
            monotonic_now,
            unix_now_seconds,
        )
        .unwrap();

        assert!(pending.session_id.len() == 32);
        assert!(pending
            .session_id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit()));
        assert_eq!(pending.device_code, "secret-device-code");
        assert_eq!(pending.expires_at, monotonic_now + Duration::from_secs(60));
        assert_eq!(pending.expires_at_ts, unix_now_seconds + 60);
        assert_eq!(pending.poll_interval(), Duration::from_secs(5));
    }

    #[test]
    fn github_device_login_constructor_rejects_unrepresentable_unix_expiry() {
        let result = PendingGitHubLogin::from_device_code_at(
            device_code(60, 5),
            verification_uri(),
            Instant::now(),
            i64::MAX - 59,
        );

        let error = match result {
            Ok(_) => panic!("Unix expiry overflow must be rejected"),
            Err(error) => error,
        };
        assert_eq!(error.kind(), GitHubDeviceFlowErrorKind::MalformedResponse);
        assert_eq!(error.to_string(), super::MALFORMED_RESPONSE_MESSAGE);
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

    #[tokio::test]
    async fn github_device_login_poll_wait_wakes_when_cancelled() {
        let pending = pending_with(
            "cancel-wait-session",
            Instant::now() + Duration::from_secs(300),
            Duration::from_secs(300),
        );
        let waiter_pending = pending.clone();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let waiter = tokio::spawn(async move {
            started_tx.send(()).unwrap();
            waiter_pending.wait_for_next_poll().await
        });
        started_rx.await.unwrap();

        assert!(pending.cancel());

        let outcome = tokio::time::timeout(Duration::from_secs(5), waiter)
            .await
            .expect("cancelled poll wait should wake before the watchdog")
            .expect("poll waiter should not panic");
        assert_eq!(outcome, GitHubPollWaitOutcome::Cancelled);
    }

    #[tokio::test]
    async fn github_device_login_poll_wait_bounds_oversized_interval_by_expiry() {
        let pending = pending_with(
            "bounded-expiry-session",
            Instant::now() + Duration::from_millis(20),
            Duration::from_secs(u64::MAX),
        );

        let outcome = tokio::time::timeout(Duration::from_secs(5), pending.wait_for_next_poll())
            .await
            .expect("expiry-bounded poll wait should finish before the watchdog");

        assert_eq!(outcome, GitHubPollWaitOutcome::Expired);
        assert!(pending.is_expired());
    }

    #[test]
    fn github_device_login_slow_down_saturates_without_wrapping() {
        let pending = pending_with(
            "saturated-interval-session",
            Instant::now() + Duration::from_secs(300),
            Duration::from_secs(u64::MAX - 2),
        );

        pending.increase_poll_interval_for_slow_down();
        pending.increase_poll_interval_for_slow_down();

        assert_eq!(pending.poll_interval(), Duration::from_secs(u64::MAX));
    }
}
