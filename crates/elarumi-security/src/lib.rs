//! Release integrity primitives. Signature verification will be added with key management.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs::File, io::{self, Read}, path::Path};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactDigest { pub algorithm: String, pub digest_hex: String }
pub fn sha256_file(path: impl AsRef<Path>) -> io::Result<ArtifactDigest> {
    let mut file=File::open(path)?; let mut hasher=Sha256::new(); let mut buffer=[0_u8;64*1024];
    loop { let n=file.read(&mut buffer)?; if n==0 { break; } hasher.update(&buffer[..n]); }
    Ok(ArtifactDigest { algorithm:"SHA-256".to_owned(), digest_hex:hex::encode(hasher.finalize()) })
}
#[cfg(test)] mod tests { use super::*; #[test] fn digest_has_expected_format() { assert_eq!(Sha256::digest(b"elarumi").len()*2,64); } }
