//! Confirmation tokens (SECURITY_MODEL §3 "Onay jetonu"). A `plan_*` command stores the exact plan here and
//! returns a random single-use token; `execute_*` can only take that stored plan back (the frontend never sends the
//! plan itself). Tokens expire after `ttl`; an unknown, reused or expired token is refused. Callers must still
//! re-validate the plan against the live state (it may have changed since it was confirmed).
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmError {
    Malformed,
    /// unknown or already used
    Unknown,
    Expired,
}

pub struct Confirmations<T> {
    ttl: Duration,
    inner: Mutex<HashMap<String, (Instant, T)>>,
}

impl<T> Confirmations<T> {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            inner: Mutex::new(HashMap::new()),
        }
    }
    pub fn issue(&self, plan: T) -> String {
        let token = random_hex(16);
        let mut m = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let ttl = self.ttl;
        m.retain(|_, (at, _)| at.elapsed() < ttl);
        m.insert(token.clone(), (Instant::now(), plan));
        token
    }
    /// Single use: the plan is removed whether or not it is still valid.
    pub fn take(&self, token: &str) -> Result<T, ConfirmError> {
        if !valid_token(token) {
            return Err(ConfirmError::Malformed);
        }
        let mut m = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let (at, plan) = m.remove(token).ok_or(ConfirmError::Unknown)?;
        if at.elapsed() >= self.ttl {
            return Err(ConfirmError::Expired);
        }
        Ok(plan)
    }
    /// Read without consuming (e.g. to show the plan again); same expiry rule.
    pub fn peek<R>(&self, token: &str, f: impl FnOnce(&T) -> R) -> Result<R, ConfirmError> {
        if !valid_token(token) {
            return Err(ConfirmError::Malformed);
        }
        let m = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let (at, plan) = m.get(token).ok_or(ConfirmError::Unknown)?;
        if at.elapsed() >= self.ttl {
            return Err(ConfirmError::Expired);
        }
        Ok(f(plan))
    }
}

pub fn valid_token(t: &str) -> bool {
    t.len() == 32
        && t.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `n` random bytes from the OS CSPRNG as lowercase hex.
pub fn random_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    fill_random(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(windows)]
fn fill_random(b: &mut [u8]) {
    use windows::Win32::Security::Cryptography::{
        BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
    };
    let st = unsafe { BCryptGenRandom(None, b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    assert!(st.is_ok(), "system RNG unavailable");
}
#[cfg(not(windows))]
fn fill_random(b: &mut [u8]) {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(b))
        .expect("system RNG unavailable");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_single_use_bound_and_expire() {
        let c = Confirmations::new(Duration::from_secs(60));
        let t = c.issue(42u32);
        assert!(valid_token(&t));
        assert_eq!(c.peek(&t, |p| *p), Ok(42));
        assert_eq!(c.take(&t), Ok(42));
        assert_eq!(c.take(&t), Err(ConfirmError::Unknown), "single use");
        assert_eq!(
            c.take("0123456789abcdef0123456789abcdef"),
            Err(ConfirmError::Unknown),
            "frontend cannot mint one"
        );
        assert_eq!(c.take("../x"), Err(ConfirmError::Malformed));
        let short = Confirmations::new(Duration::from_millis(1));
        let t2 = short.issue(1u8);
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(short.take(&t2), Err(ConfirmError::Expired));
        assert_ne!(random_hex(16), random_hex(16));
    }
}
