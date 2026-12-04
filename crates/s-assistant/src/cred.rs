//! API keys live only in Windows Credential Manager (ADR-0005): generic credentials, per user, target
//! `S.Assistant/<provider>` (test runs use their own `S.Assistant.test-<key>/` prefix so a QA run never reads,
//! writes or deletes the user's real entries). A key is read only inside the request that needs it and is never
//! returned over IPC, logged, stored in SQLite or put in an error.
use crate::model::ProviderId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredError {
    Invalid,
    Unavailable,
}

pub trait SecretStore: Send + Sync {
    fn set(&self, p: ProviderId, secret: &str) -> Result<(), CredError>;
    fn get(&self, p: ProviderId) -> Option<String>;
    fn has(&self, p: ProviderId) -> bool {
        self.get(p).is_some()
    }
    fn delete(&self, p: ProviderId) -> Result<(), CredError>;
}

/// Accepts printable ASCII without spaces, 8–512 chars (all supported providers' key formats).
pub fn valid_key(k: &str) -> bool {
    (8..=512).contains(&k.len()) && k.bytes().all(|b| (0x21..=0x7e).contains(&b))
}

#[cfg(windows)]
pub struct WinCred {
    prefix: String,
}

#[cfg(windows)]
impl WinCred {
    /// `test_key`: Some in QA / test runs (isolated target names).
    pub fn new(test_key: Option<&str>) -> Self {
        let prefix = match test_key {
            Some(k) => {
                let tag: String = k
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .rev()
                    .take(12)
                    .collect();
                format!("S.Assistant.test-{tag}/")
            }
            None => "S.Assistant/".to_owned(),
        };
        Self { prefix }
    }
    pub fn target(&self, p: ProviderId) -> String {
        format!("{}{}", self.prefix, p.as_str())
    }
}

#[cfg(windows)]
impl SecretStore for WinCred {
    fn set(&self, p: ProviderId, secret: &str) -> Result<(), CredError> {
        use windows::Win32::Security::Credentials::*;
        use windows::core::PWSTR;
        if !p.needs_key() || !valid_key(secret) {
            return Err(CredError::Invalid);
        }
        let target: Vec<u16> = self.target(p).encode_utf16().chain([0]).collect();
        let user: Vec<u16> = "S".encode_utf16().chain([0]).collect();
        let mut blob = secret.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_ptr() as *mut u16),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: PWSTR(user.as_ptr() as *mut u16),
            ..Default::default()
        };
        let r = unsafe { CredWriteW(&cred, 0) };
        // wipe our copy of the secret
        blob.iter_mut().for_each(|b| *b = 0);
        r.map_err(|_| CredError::Unavailable)
    }

    fn get(&self, p: ProviderId) -> Option<String> {
        use windows::Win32::Security::Credentials::*;
        use windows::core::HSTRING;
        if !p.needs_key() {
            return None;
        }
        let mut out: *mut CREDENTIALW = std::ptr::null_mut();
        unsafe {
            CredReadW(
                &HSTRING::from(self.target(p)),
                CRED_TYPE_GENERIC,
                None,
                &mut out,
            )
            .ok()?;
            if out.is_null() {
                return None;
            }
            let c = &*out;
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            let s = std::str::from_utf8(bytes).ok().map(str::to_owned);
            CredFree(out as *const core::ffi::c_void);
            s.filter(|k| valid_key(k))
        }
    }

    fn delete(&self, p: ProviderId) -> Result<(), CredError> {
        use windows::Win32::Security::Credentials::*;
        use windows::core::HSTRING;
        if !p.needs_key() {
            return Err(CredError::Invalid);
        }
        match unsafe { CredDeleteW(&HSTRING::from(self.target(p)), CRED_TYPE_GENERIC, None) } {
            Ok(()) => Ok(()),
            // ERROR_NOT_FOUND: nothing stored is fine
            Err(e) if (e.code().0 as u32 & 0xffff) == 1168 => Ok(()),
            Err(_) => Err(CredError::Unavailable),
        }
    }
}

/// In-memory store (unit tests; non-Windows builds).
#[derive(Default)]
pub struct Memory(std::sync::Mutex<std::collections::HashMap<ProviderId, String>>);

impl SecretStore for Memory {
    fn set(&self, p: ProviderId, secret: &str) -> Result<(), CredError> {
        if !p.needs_key() || !valid_key(secret) {
            return Err(CredError::Invalid);
        }
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(p, secret.to_owned());
        Ok(())
    }
    fn get(&self, p: ProviderId) -> Option<String> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&p)
            .cloned()
    }
    fn delete(&self, p: ProviderId) -> Result<(), CredError> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&p);
        Ok(())
    }
}
