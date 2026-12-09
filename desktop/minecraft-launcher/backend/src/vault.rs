//! Keeps sign-in secrets off the disk in plain text.
//!
//! The accounts (including Microsoft refresh tokens) are stored in one file, encrypted with
//! AES-256-GCM. The 32-byte key lives in the operating system's credential store (Windows Credential
//! Manager, macOS Keychain, Linux kernel keyring) so the file is useless without the logged-in user's
//! session. The key is small on purpose: Windows refuses credentials over about 2.5 KB.
//!
//! If the credential store cannot be used, the key is derived from the user name, computer name and
//! data folder instead. That is obfuscation, not protection against someone who has both the file and
//! the account: the file says which kind it is, and the app tells the user.
use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

type Result<T> = std::result::Result<T, String>;

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
const SERVICE: &str = "Nodexity Launcher";
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
const ACCOUNT: &str = "accounts-key";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyKind {
    /// Key held by the operating system's credential store.
    Keyring,
    /// Key derived from the computer and user; weaker.
    Machine,
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    v: u32,
    kind: KeyKind,
    data: String,
}

pub fn seal(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let mut out = nonce.to_vec();
    out.extend(cipher.encrypt(&nonce, plaintext).map_err(|_| "Could not encrypt the accounts".to_string())?);
    Ok(out)
}

pub fn open(key: &[u8; 32], sealed: &[u8]) -> Result<Vec<u8>> {
    if sealed.len() < 12 + 16 {
        return Err("The accounts file is damaged".into());
    }
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    cipher.decrypt(Nonce::from_slice(&sealed[..12]), &sealed[12..])
        .map_err(|_| "The accounts file could not be opened (wrong key or damaged). Sign in again.".to_string())
}

fn machine_key(data_dir: &Path) -> [u8; 32] {
    let who = |k: &str| std::env::var(k).unwrap_or_default();
    let mut h = Sha256::new();
    for part in ["nodexity-launcher-v1", &who("USERNAME"), &who("USER"), &who("COMPUTERNAME"), &who("HOSTNAME"), &data_dir.to_string_lossy()] {
        h.update(part.as_bytes());
        h.update([0]);
    }
    h.finalize().into()
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn keyring_key() -> Result<[u8; 32]> {
    let entry = keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| e.to_string())?;
    match entry.get_password() {
        Ok(text) => {
            let bytes = STANDARD.decode(text.trim()).map_err(|e| e.to_string())?;
            bytes.try_into().map_err(|_| "The stored key has the wrong size".to_string())
        }
        Err(keyring::Error::NoEntry) => {
            let key: [u8; 32] = Aes256Gcm::generate_key(OsRng).into();
            entry.set_password(&STANDARD.encode(key)).map_err(|e| e.to_string())?;
            // Read it back: some systems accept a write and then forget it.
            let back = entry.get_password().map_err(|e| e.to_string())?;
            if STANDARD.decode(back.trim()).ok().as_deref() == Some(key.as_slice()) {
                Ok(key)
            } else {
                Err("The credential store did not keep the key".to_string())
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn keyring_key() -> Result<[u8; 32]> {
    Err("No credential store on this system".into())
}

/// Loads (or makes) the key. A file that was written with a machine key is opened with a machine key.
fn key_for(kind: Option<KeyKind>, data_dir: &Path) -> (KeyKind, [u8; 32]) {
    match kind {
        Some(KeyKind::Machine) => (KeyKind::Machine, machine_key(data_dir)),
        _ => match keyring_key() {
            Ok(k) => (KeyKind::Keyring, k),
            Err(_) => (KeyKind::Machine, machine_key(data_dir)),
        },
    }
}

/// Reads the decrypted contents of the file, or `None` if there is no file yet.
pub fn load(file: &Path, data_dir: &Path) -> Result<Option<(Vec<u8>, KeyKind)>> {
    let text = match fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let envelope: Envelope = serde_json::from_str(&text).map_err(|_| "The accounts file is damaged".to_string())?;
    let (kind, key) = key_for(Some(envelope.kind), data_dir);
    let sealed = STANDARD.decode(envelope.data).map_err(|_| "The accounts file is damaged".to_string())?;
    Ok(Some((open(&key, &sealed)?, kind)))
}

/// Encrypts and writes. Returns which kind of key protected it.
pub fn store(file: &Path, data_dir: &Path, plaintext: &[u8], prefer: Option<KeyKind>) -> Result<KeyKind> {
    let (kind, key) = key_for(prefer, data_dir);
    let envelope = Envelope { v: 1, kind, data: STANDARD.encode(seal(&key, plaintext)?) };
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = file.with_extension("tmp");
    fs::write(&tmp, serde_json::to_string(&envelope).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&tmp, file).map_err(|e| e.to_string())?;
    Ok(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_for_a_large_secret_and_wrong_key_fails() {
        let key = [7u8; 32];
        // Larger than the 2.5 KB a Windows credential can hold: the file carries it, not the store.
        let secret = "x".repeat(4096);
        let sealed = seal(&key, secret.as_bytes()).unwrap();
        assert!(!sealed.windows(16).any(|w| w == &secret.as_bytes()[..16]), "plain text must not appear");
        assert_eq!(open(&key, &sealed).unwrap(), secret.as_bytes());
        assert!(open(&[8u8; 32], &sealed).is_err());
        let mut damaged = sealed.clone();
        *damaged.last_mut().unwrap() ^= 1;
        assert!(open(&key, &damaged).is_err());
        assert!(open(&key, &[1, 2, 3]).is_err());
        // The same text seals differently every time.
        assert_ne!(seal(&key, b"a").unwrap(), seal(&key, b"a").unwrap());
    }

    #[test]
    fn machine_key_file_round_trip() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("accounts.enc");
        assert!(load(&file, t.path()).unwrap().is_none());
        let kind = store(&file, t.path(), b"refresh-token-made-up", Some(KeyKind::Machine)).unwrap();
        assert_eq!(kind, KeyKind::Machine);
        let (plain, kind) = load(&file, t.path()).unwrap().unwrap();
        assert_eq!((plain.as_slice(), kind), (b"refresh-token-made-up".as_slice(), KeyKind::Machine));
        assert!(!fs::read_to_string(&file).unwrap().contains("refresh-token"));
        // A different data folder derives a different key.
        assert!(load(&file, &t.path().join("other")).is_err());
    }

    /// Needs a real credential store, so it only runs when asked: `cargo test -- --ignored`.
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    #[test]
    #[ignore]
    fn real_credential_store_keeps_the_key() {
        let a = keyring_key().unwrap();
        let b = keyring_key().unwrap();
        assert_eq!(a, b);
    }
}
