//! Edition-aware community-content metadata and path validation.
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind { JavaMod, ResourcePack, ShaderPack, BedrockAddon, BedrockResourcePack }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: ContentKind,
    pub game_versions: Vec<String>,
    pub loader: Option<String>,
    pub sha256: String,
}

#[derive(Debug, Error)]
pub enum ContentError {
    #[error("Content identifier is invalid")] InvalidId,
    #[error("Content path escapes its installation directory")] UnsafePath,
    #[error("Content hash must be a 64-character SHA-256 hex digest")] InvalidHash,
}

impl ContentManifest {
    pub fn validate(&self) -> Result<(), ContentError> {
        if self.id.is_empty() || self.id.len() > 128 ||
            !self.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(ContentError::InvalidId);
        }
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ContentError::InvalidHash);
        }
        Ok(())
    }
}

/// Accept only normal relative paths; reject roots, parent traversal and prefixes.
pub fn safe_content_destination(root: &Path, relative: &Path) -> Result<PathBuf, ContentError> {
    if relative.as_os_str().is_empty() || relative.components().any(|part| {
        !matches!(part, Component::Normal(_))
    }) {
        return Err(ContentError::UnsafePath);
    }
    Ok(root.join(relative))
}
