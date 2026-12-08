//! Keys and the encrypted byte stream of an archive. Every archive has its own random 256-bit data key; what differs
//! is how that key is protected: by Windows (DPAPI, this user account) or by a password (Argon2id → key wrap).
//! Primitives come from RustCrypto and Windows; this file only connects them.
use aead_stream::{DecryptorBE32, EncryptorBE32};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use zeroize::Zeroizing;

/// plaintext bytes per encrypted chunk
pub const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;
pub const PASSWORD_MIN: usize = 10;
pub const PASSWORD_MAX: usize = 256;

pub type Secret = Zeroizing<Vec<u8>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyError {
    /// a password is needed
    NeedPassword,
    /// wrong password, or the header was changed
    WrongPassword,
    /// protected for another Windows account or computer
    OtherAccount,
    /// unknown or out-of-range parameters
    Unsupported,
    Failed,
}

/// Public key information in the archive header (nothing here is secret).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Wrap {
    None,
    /// data key protected by Windows for the current user (hex)
    Account {
        key: String,
    },
    /// Argon2id(password, salt) → XChaCha20-Poly1305 key wrap (all hex)
    Password {
        m_kib: u32,
        t: u32,
        p: u32,
        salt: String,
        nonce: String,
        key: String,
    },
}

pub fn random(n: usize) -> Secret {
    unhex(&s_security::confirm::random_hex(n)).unwrap_or_default()
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn unhex(s: &str) -> Option<Secret> {
    if !s.is_ascii() || !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
        .collect::<Option<Vec<u8>>>()
        .map(Zeroizing::new)
}

// RFC 9106 §4, second recommended option: 3 passes, 4 lanes, 64 MiB
const M_KIB: u32 = 64 * 1024;
const T: u32 = 3;
const P: u32 = 4;

fn derive(
    password: &str,
    salt: &[u8],
    m: u32,
    t: u32,
    p: u32,
) -> Result<Zeroizing<[u8; 32]>, KeyError> {
    // a foreign header must not be able to ask for unbounded work, nor for a trivially weak key
    if !(8 * 1024..=256 * 1024).contains(&m)
        || !(1..=10).contains(&t)
        || !(1..=8).contains(&p)
        || !(16..=64).contains(&salt.len())
    {
        return Err(KeyError::Unsupported);
    }
    let params = Params::new(m, t, p, Some(32)).map_err(|_| KeyError::Unsupported)?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, out.as_mut())
        .map_err(|_| KeyError::Failed)?;
    Ok(out)
}

fn wrap_aad(id: &str) -> Vec<u8> {
    format!("S Backup key v1|{id}").into_bytes()
}

fn cipher(key: &[u8]) -> Result<XChaCha20Poly1305, KeyError> {
    XChaCha20Poly1305::new_from_slice(key).map_err(|_| KeyError::Failed)
}

pub enum Protect<'a> {
    None,
    Account,
    Password(&'a str),
}

/// A new data key and its protected form. `id` binds the wrap to this archive.
pub fn new_key(how: &Protect<'_>, id: &str) -> Result<(Option<Secret>, Wrap), KeyError> {
    let key = random(32);
    match how {
        Protect::None => Ok((None, Wrap::None)),
        Protect::Account => {
            let w = dpapi::protect(&key, &wrap_aad(id)).ok_or(KeyError::Failed)?;
            Ok((Some(key), Wrap::Account { key: hex(&w) }))
        }
        Protect::Password(pw) => {
            let (salt, nonce) = (random(16), random(24));
            let kek = derive(pw, &salt, M_KIB, T, P)?;
            let n = XNonce::try_from(&nonce[..]).map_err(|_| KeyError::Failed)?;
            let w = cipher(kek.as_ref())?
                .encrypt(
                    &n,
                    Payload {
                        msg: &key,
                        aad: &wrap_aad(id),
                    },
                )
                .map_err(|_| KeyError::Failed)?;
            Ok((
                Some(key),
                Wrap::Password {
                    m_kib: M_KIB,
                    t: T,
                    p: P,
                    salt: hex(&salt),
                    nonce: hex(&nonce),
                    key: hex(&w),
                },
            ))
        }
    }
}

pub fn open_key(w: &Wrap, id: &str, password: Option<&str>) -> Result<Option<Secret>, KeyError> {
    let k = match w {
        Wrap::None => return Ok(None),
        Wrap::Account { key } => {
            let blob = unhex(key)
                .filter(|b| b.len() <= 4096)
                .ok_or(KeyError::Unsupported)?;
            dpapi::unprotect(&blob, &wrap_aad(id)).ok_or(KeyError::OtherAccount)?
        }
        Wrap::Password {
            m_kib,
            t,
            p,
            salt,
            nonce,
            key,
        } => {
            let pw = password.ok_or(KeyError::NeedPassword)?;
            if pw.len() > PASSWORD_MAX * 4 {
                return Err(KeyError::WrongPassword);
            }
            let (salt, nonce, key) = (unhex(salt), unhex(nonce), unhex(key));
            let (Some(salt), Some(nonce), Some(key)) = (salt, nonce, key) else {
                return Err(KeyError::Unsupported);
            };
            let n = XNonce::try_from(&nonce[..]).map_err(|_| KeyError::Unsupported)?;
            let kek = derive(pw, &salt, *m_kib, *t, *p)?;
            cipher(kek.as_ref())?
                .decrypt(
                    &n,
                    Payload {
                        msg: &key,
                        aad: &wrap_aad(id),
                    },
                )
                .map(Zeroizing::new)
                .map_err(|_| KeyError::WrongPassword)?
        }
    };
    if k.len() != 32 {
        return Err(KeyError::Unsupported);
    }
    Ok(Some(k))
}

// ── chunked stream ──

fn bad(m: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m)
}

/// Encrypts in `CHUNK` pieces (or passes bytes through without a key). `finish` writes the authenticated last chunk.
pub struct Sealer<W: Write> {
    out: W,
    enc: Option<EncryptorBE32<XChaCha20Poly1305>>,
    aad: [u8; 32],
    buf: Vec<u8>,
}
impl<W: Write> Sealer<W> {
    pub fn new(out: W, key: Option<&[u8]>, nonce: &[u8], aad: [u8; 32]) -> Result<Self, KeyError> {
        let enc = match key {
            None => None,
            Some(k) => Some(EncryptorBE32::new(
                &Key::try_from(k).map_err(|_| KeyError::Failed)?,
                nonce.try_into().map_err(|_| KeyError::Failed)?,
            )),
        };
        Ok(Self {
            out,
            enc,
            aad,
            buf: Vec::with_capacity(CHUNK),
        })
    }
    pub fn finish(mut self) -> io::Result<W> {
        if let Some(e) = self.enc.take() {
            let c = e
                .encrypt_last(Payload {
                    msg: &self.buf,
                    aad: &self.aad,
                })
                .map_err(|_| bad("encrypt"))?;
            self.out.write_all(&c)?;
        } else {
            self.out.write_all(&self.buf)?;
        }
        Ok(self.out)
    }
}
impl<W: Write> Write for Sealer<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        // a full buffer is sent only when more data follows: the last chunk must go through `finish`
        if self.buf.len() == CHUNK {
            match &mut self.enc {
                Some(e) => {
                    let c = e
                        .encrypt_next(Payload {
                            msg: &self.buf,
                            aad: &self.aad,
                        })
                        .map_err(|_| bad("encrypt"))?;
                    self.out.write_all(&c)?;
                }
                None => self.out.write_all(&self.buf)?,
            }
            self.buf.clear();
        }
        let n = b.len().min(CHUNK - self.buf.len());
        self.buf.extend_from_slice(&b[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reads exactly `left` stored bytes; every chunk is authenticated before a byte of it is handed out, and the end is
/// only accepted as the authenticated last chunk (truncation and reordering fail).
pub struct Opener<R: Read> {
    src: R,
    left: u64,
    dec: Option<DecryptorBE32<XChaCha20Poly1305>>,
    encrypted: bool,
    aad: [u8; 32],
    buf: Zeroizing<Vec<u8>>,
    at: usize,
}
impl<R: Read> Opener<R> {
    pub fn new(
        src: R,
        left: u64,
        key: Option<&[u8]>,
        nonce: &[u8],
        aad: [u8; 32],
    ) -> Result<Self, KeyError> {
        let dec = match key {
            None => None,
            Some(k) => Some(DecryptorBE32::new(
                &Key::try_from(k).map_err(|_| KeyError::Unsupported)?,
                nonce.try_into().map_err(|_| KeyError::Unsupported)?,
            )),
        };
        Ok(Self {
            src,
            left,
            encrypted: dec.is_some(),
            dec,
            aad,
            buf: Zeroizing::new(Vec::new()),
            at: 0,
        })
    }
    fn fill(&mut self) -> io::Result<()> {
        let size = (CHUNK + if self.encrypted { TAG } else { 0 }) as u64;
        let take = size.min(self.left);
        let mut c = vec![0u8; take as usize];
        self.src.read_exact(&mut c)?;
        self.left -= take;
        self.at = 0;
        if !self.encrypted {
            self.buf = Zeroizing::new(c);
            return Ok(());
        }
        let p = Payload {
            msg: &c,
            aad: &self.aad,
        };
        let plain = if self.left == 0 {
            self.dec
                .take()
                .ok_or_else(|| bad("after end"))?
                .decrypt_last(p)
        } else {
            self.dec
                .as_mut()
                .ok_or_else(|| bad("after end"))?
                .decrypt_next(p)
        };
        self.buf = Zeroizing::new(plain.map_err(|_| bad("authentication"))?);
        Ok(())
    }
}
impl<R: Read> Read for Opener<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.at == self.buf.len() {
            if self.left == 0 {
                // an encrypted stream that never delivered its last chunk is not complete
                return if self.dec.is_some() {
                    Err(bad("truncated"))
                } else {
                    Ok(0)
                };
            }
            self.fill()?;
        }
        let n = out.len().min(self.buf.len() - self.at);
        out[..n].copy_from_slice(&self.buf[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

#[cfg(windows)]
mod dpapi {
    use super::Secret;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    use windows::core::PCWSTR;
    use zeroize::{Zeroize, Zeroizing};

    fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: b.len() as u32,
            pbData: b.as_ptr() as *mut u8,
        }
    }
    /// Copy a blob Windows allocated, then wipe and free it.
    fn take(o: CRYPT_INTEGER_BLOB) -> Option<Secret> {
        if o.pbData.is_null() {
            return None;
        }
        // SAFETY: on success Windows returns `cbData` initialised bytes in a LocalAlloc block that this code owns;
        // it is read and wiped once and freed exactly once.
        unsafe {
            let s = std::slice::from_raw_parts_mut(o.pbData, o.cbData as usize);
            let v = Zeroizing::new(s.to_vec());
            s.zeroize();
            let _ = LocalFree(Some(HLOCAL(o.pbData.cast())));
            Some(v)
        }
    }
    pub fn protect(data: &[u8], entropy: &[u8]) -> Option<Secret> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: the input blobs point to live slices Windows only reads; `out` is a valid out parameter.
        unsafe {
            CryptProtectData(
                &blob(data),
                PCWSTR::null(),
                Some(&blob(entropy)),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        }
        .ok()?;
        take(out)
    }
    pub fn unprotect(data: &[u8], entropy: &[u8]) -> Option<Secret> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: as above.
        unsafe {
            CryptUnprotectData(
                &blob(data),
                None,
                Some(&blob(entropy)),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        }
        .ok()?;
        take(out)
    }
}
#[cfg(not(windows))]
mod dpapi {
    use super::Secret;
    pub fn protect(_: &[u8], _: &[u8]) -> Option<Secret> {
        None
    }
    pub fn unprotect(_: &[u8], _: &[u8]) -> Option<Secret> {
        None
    }
}
