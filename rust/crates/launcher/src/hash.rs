//! Hash checks for every file that is downloaded: a file is only kept when it matches.
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use std::{fs, io::Read, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algo {
    Sha1,
    Sha256,
    Sha512,
}

/// What a file must hash to. Hex, compared without regard to case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub algo: Algo,
    pub hex: String,
}

impl Expected {
    pub fn sha1(hex: impl Into<String>) -> Self {
        Self { algo: Algo::Sha1, hex: hex.into() }
    }
    pub fn sha512(hex: impl Into<String>) -> Self {
        Self { algo: Algo::Sha512, hex: hex.into() }
    }
    pub fn sha256(hex: impl Into<String>) -> Self {
        Self { algo: Algo::Sha256, hex: hex.into() }
    }
    pub fn matches(&self, actual_hex: &str) -> bool {
        self.hex.eq_ignore_ascii_case(actual_hex)
    }
}

/// A running hash of any of the three kinds.
pub enum Hasher {
    Sha1(Sha1),
    Sha256(Sha256),
    Sha512(Sha512),
}

impl Hasher {
    pub fn new(algo: Algo) -> Self {
        match algo {
            Algo::Sha1 => Self::Sha1(Sha1::new()),
            Algo::Sha256 => Self::Sha256(Sha256::new()),
            Algo::Sha512 => Self::Sha512(Sha512::new()),
        }
    }
    pub fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Sha1(h) => h.update(bytes),
            Self::Sha256(h) => h.update(bytes),
            Self::Sha512(h) => h.update(bytes),
        }
    }
    pub fn finish(self) -> String {
        match self {
            Self::Sha1(h) => hex(&h.finalize()),
            Self::Sha256(h) => hex(&h.finalize()),
            Self::Sha512(h) => hex(&h.finalize()),
        }
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hash_bytes(algo: Algo, bytes: &[u8]) -> String {
    let mut h = Hasher::new(algo);
    h.update(bytes);
    h.finish()
}

pub fn hash_file(algo: Algo, path: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut h = Hasher::new(algo);
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(h.finish());
        }
        h.update(&buffer[..n]);
    }
}

/// True when the file exists and has the expected hash (and size, when one is given).
pub fn file_is_good(path: &Path, expected: Option<&Expected>, size: Option<u64>) -> bool {
    let Ok(meta) = fs::metadata(path) else { return false };
    if !meta.is_file() || size.is_some_and(|s| s != meta.len()) {
        return false;
    }
    match expected {
        Some(e) => hash_file(e.algo, path).is_ok_and(|actual| e.matches(&actual)),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_digests() {
        assert_eq!(hash_bytes(Algo::Sha1, b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(hash_bytes(Algo::Sha256, b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(hash_bytes(Algo::Sha512, b"abc").starts_with("ddaf35a193617aba"));
    }

    #[test]
    fn file_check_catches_changes_and_wrong_size() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.jar");
        fs::write(&p, b"abc").unwrap();
        let good = Expected::sha1("A9993E364706816ABA3E25717850C26C9CD0D89D");
        assert!(file_is_good(&p, Some(&good), Some(3)));
        assert!(!file_is_good(&p, Some(&good), Some(4)));
        fs::write(&p, b"abd").unwrap();
        assert!(!file_is_good(&p, Some(&good), None));
        assert!(!file_is_good(&t.path().join("none"), None, None));
    }
}
