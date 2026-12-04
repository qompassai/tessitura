//! The oracle set (DESIGN.md §4): artefacts of record the Rust
//! implementation is proven against — never against the Python text.
//! Artefacts stay in their seats; this manifest references them by
//! path + sha256 and verifies them by hash.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const MANIFEST_FORMAT: &str = "tessitura-oracle-manifest/1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OracleEntry {
    /// Oracle id from DESIGN.md §4: O1..O8.
    pub oracle: String,
    /// What this artefact proves (its role in the oracle).
    pub role: String,
    /// Machine the artefact lives on ("primo" seat or "hatch" workspace).
    pub host: String,
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OracleManifest {
    pub format: String,
    pub entries: Vec<OracleEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EntryStatus {
    Verified,
    HashMismatch { actual: String },
    SizeMismatch { actual: u64 },
    Missing,
}

impl OracleManifest {
    pub fn load(text: &str) -> Result<OracleManifest, String> {
        let m: OracleManifest =
            serde_json::from_str(text).map_err(|e| format!("manifest parse: {e}"))?;
        if m.format != MANIFEST_FORMAT {
            return Err(format!(
                "manifest format must be {MANIFEST_FORMAT}, got {}",
                m.format
            ));
        }
        Ok(m)
    }

    /// Verify one entry against the local filesystem. Entries whose
    /// host is not this machine are the caller's responsibility; this
    /// checks the file at the entry's path as it exists here.
    pub fn verify_entry(entry: &OracleEntry) -> EntryStatus {
        let path = Path::new(&entry.path);
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(_) => return EntryStatus::Missing,
        };
        if bytes.len() as u64 != entry.bytes {
            return EntryStatus::SizeMismatch {
                actual: bytes.len() as u64,
            };
        }
        let digest = Sha256::digest(&bytes);
        let actual: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        if actual != entry.sha256 {
            return EntryStatus::HashMismatch { actual };
        }
        EntryStatus::Verified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_roundtrips() {
        let m = OracleManifest {
            format: MANIFEST_FORMAT.to_string(),
            entries: vec![OracleEntry {
                oracle: "O1".to_string(),
                role: "heir GLB".to_string(),
                host: "primo".to_string(),
                path: "/nonexistent".to_string(),
                sha256: "00".to_string(),
                bytes: 3,
            }],
        };
        let text = serde_json::to_string(&m).unwrap();
        assert_eq!(OracleManifest::load(&text).unwrap(), m);
    }

    #[test]
    fn verify_reports_missing() {
        let e = OracleEntry {
            oracle: "O1".to_string(),
            role: "x".to_string(),
            host: "primo".to_string(),
            path: "/definitely/not/here.bin".to_string(),
            sha256: "00".to_string(),
            bytes: 1,
        };
        assert_eq!(OracleManifest::verify_entry(&e), EntryStatus::Missing);
    }
}
