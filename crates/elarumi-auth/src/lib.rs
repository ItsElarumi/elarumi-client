//! Authentication boundary. Tokens are opaque and must be supplied by an OS-backed
//! credential store; this crate deliberately has no password or token persistence.
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityProvider { Microsoft }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountIdentity {
    pub provider: IdentityProvider,
    pub subject: String,
    pub display_name: String,
}

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("No supported identity provider is configured")]
    NotConfigured,
    #[error("Account does not own the required Minecraft entitlement")]
    MissingEntitlement,
    #[error("Authentication response was invalid")]
    InvalidResponse,
}

/// A redacted marker for a secret held by the platform credential vault.
/// Secret bytes are intentionally not Debug/Display-able.
pub struct CredentialHandle { opaque_id: String }
impl CredentialHandle {
    pub fn from_vault_id(id: String) -> Result<Self, AuthError> {
        if id.is_empty() { return Err(AuthError::InvalidResponse); }
        Ok(Self { opaque_id: id })
    }
    pub fn vault_id(&self) -> &str { &self.opaque_id }
}
