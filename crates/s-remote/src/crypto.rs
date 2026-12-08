//! Random secrets (OS CSPRNG through `s_security::confirm::random_hex`), SHA-256 digests and constant-time compare.
//! Plain tokens live only in memory long enough to be put into a `Set-Cookie` header; storage keeps digests.
use sha2::{Digest, Sha256};

/// 256-bit secret as 64 lowercase hex characters.
pub fn secret() -> String {
    s_security::confirm::random_hex(32)
}

/// 128-bit identifier as 32 lowercase hex characters.
pub fn ident() -> String {
    s_security::confirm::random_hex(16)
}

pub fn sha256_hex(s: &str) -> String {
    let d = Sha256::digest(s.as_bytes());
    d.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_bytes(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p);
    }
    h.finalize().into()
}

/// Compare without an early exit on the first differing byte.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut d = 0u8;
    for (x, y) in a.iter().zip(b) {
        d |= x ^ y;
    }
    d == 0
}

pub fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Six-digit comparison code shown on both screens during pairing (not a secret on its own).
pub fn comparison_code() -> String {
    let h = s_security::confirm::random_hex(4);
    let n = u32::from_str_radix(&h, 16).unwrap_or(0) % 1_000_000;
    format!("{n:06}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn secrets_are_long_random_and_hex() {
        let a = secret();
        let b = secret();
        assert!(is_hex(&a, 64) && is_hex(&b, 64) && a != b);
        assert!(is_hex(&ident(), 32));
        assert_eq!(comparison_code().len(), 6);
        assert!(ct_eq(b"abc", b"abc") && !ct_eq(b"abc", b"abd") && !ct_eq(b"ab", b"abc"));
        assert_eq!(
            sha256_hex("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
