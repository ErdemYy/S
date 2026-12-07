//! Incremental SHA-256 / SHA-1 with Windows CNG (no new crate). Used to verify downloads while they stream.
use windows::Win32::Security::Cryptography::{
    BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE, BCRYPT_SHA1_ALG_HANDLE, BCRYPT_SHA256_ALG_HANDLE,
    BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData,
};

pub struct Hasher {
    h: BCRYPT_HASH_HANDLE,
    len: usize,
}

// SAFETY: the hash object is used by one thread at a time (owned)
unsafe impl Send for Hasher {}

impl Hasher {
    fn new(alg: BCRYPT_ALG_HANDLE, len: usize) -> Option<Hasher> {
        let mut h = BCRYPT_HASH_HANDLE::default();
        // SAFETY: pseudo-handle algorithm, CNG-managed hash object
        unsafe { BCryptCreateHash(alg, &mut h, None, None, 0) }
            .is_ok()
            .then_some(Hasher { h, len })
    }
    pub fn sha256() -> Option<Hasher> {
        Self::new(BCRYPT_SHA256_ALG_HANDLE, 32)
    }
    pub fn sha1() -> Option<Hasher> {
        Self::new(BCRYPT_SHA1_ALG_HANDLE, 20)
    }
    pub fn update(&mut self, data: &[u8]) -> bool {
        // CNG takes at most u32::MAX bytes per call
        data.chunks(1 << 30)
            // SAFETY: live hash handle, input borrowed for the call
            .all(|c| unsafe { BCryptHashData(self.h, c, 0) }.is_ok())
    }
    pub fn hex(self) -> Option<String> {
        let mut out = vec![0u8; self.len];
        // SAFETY: output buffer of the algorithm's digest length
        let ok = unsafe { BCryptFinishHash(self.h, &mut out, 0) }.is_ok();
        ok.then(|| out.iter().map(|b| format!("{b:02x}")).collect())
    }
}

impl Drop for Hasher {
    fn drop(&mut self) {
        // SAFETY: created in `new`, destroyed once
        unsafe {
            let _ = BCryptDestroyHash(self.h);
        }
    }
}
