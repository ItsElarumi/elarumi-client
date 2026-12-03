//! Microsoft device-code authentication and OS-backed credential storage.
//! The launcher never asks for a Microsoft password. Register an application ID
//! in Microsoft Entra and pass it through AuthConfig; no client ID is hard-coded.
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{thread, time::Duration};
use thiserror::Error;

const MS_BASE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const XBOX_USER_AUTH: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XBOX_XSTS: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_ENTITLEMENTS: &str = "https://api.minecraftservices.com/entitlements/mcstore";
const MC_PROFILE: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IdentityProvider { Microsoft }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountIdentity {
    pub provider: IdentityProvider,
    pub subject: String,
    pub display_name: String,
    pub uuid: String,
    pub xuid: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub microsoft_client_id: String,
    pub poll_timeout: Duration,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
    pub expires_in: u64,
    #[serde(default = "default_interval")]
    pub interval: u64,
}
fn default_interval() -> u64 { 5 }

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("Register an official Microsoft Entra application and configure its client ID")]
    NotConfigured,
    #[error("Microsoft sign-in request failed: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Authentication response was invalid: {0}")]
    InvalidResponse(String),
    #[error("This Microsoft account does not own Minecraft Java Edition")]
    MissingEntitlement,
    #[error("Microsoft sign-in timed out or was cancelled")]
    Timeout,
    #[error("Credential vault error: {0}")]
    Vault(String),
}

#[derive(Debug, Clone)]
#[derive(Debug, Clone)]
pub struct CredentialHandle { opaque_id: String }
impl CredentialHandle {
    pub fn from_vault_id(id: String) -> Result<Self, AuthError> {
        if id.trim().is_empty() { return Err(AuthError::InvalidResponse("empty vault key".into())); }
        Ok(Self { opaque_id: id })
    }
    pub fn vault_id(&self) -> &str { &self.opaque_id }
}

#[derive(Debug, Clone)]
pub struct AuthenticatedAccount {
    pub identity: AccountIdentity,
    pub credential: CredentialHandle,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}
#[derive(Debug, Deserialize)]
struct DeviceStartResponse {
    device_code: Option<String>,
    user_code: Option<String>,
    verification_uri: Option<String>,
    message: Option<String>,
    expires_in: Option<u64>,
    interval: Option<u64>,
    error: Option<String>,
    error_description: Option<String>,
}

/// Starts the official Microsoft device-code flow. Display the returned message
/// verbatim and let the user complete sign-in on Microsoft's own website.
pub fn begin_device_code(config: &AuthConfig) -> Result<DeviceCode, AuthError> {
    if config.microsoft_client_id.trim().is_empty() { return Err(AuthError::NotConfigured); }
    let client = Client::builder().timeout(Duration::from_secs(20)).build()?;
    let response: DeviceStartResponse = client.post(format!("{MS_BASE}/devicecode"))
        .form(&[
            ("client_id", config.microsoft_client_id.as_str()),
            ("scope", "XboxLive.signin offline_access"),
        ]).send()?.error_for_status()?.json()?;
    if let Some(error) = response.error {
        return Err(AuthError::InvalidResponse(format!("{error}: {}", response.error_description.unwrap_or_default())));
    }
    Ok(DeviceCode {
        device_code: response.device_code.ok_or_else(|| AuthError::InvalidResponse("missing device_code".into()))?,
        user_code: response.user_code.ok_or_else(|| AuthError::InvalidResponse("missing user_code".into()))?,
        verification_uri: response.verification_uri.ok_or_else(|| AuthError::InvalidResponse("missing verification_uri".into()))?,
        message: response.message.unwrap_or_else(|| "Complete sign-in in your browser".into()),
        expires_in: response.expires_in.unwrap_or(900),
        interval: response.interval.unwrap_or(5),
    })
}

/// Polls Microsoft's token endpoint, exchanges the token through Xbox Live/XSTS,
/// then verifies Minecraft ownership and retrieves the public profile.
pub fn complete_device_code(
    config: &AuthConfig,
    device: &DeviceCode,
) -> Result<AuthenticatedAccount, AuthError> {
    if config.microsoft_client_id.trim().is_empty() { return Err(AuthError::NotConfigured); }
    let client = Client::builder().timeout(Duration::from_secs(25)).build()?;
    let deadline = std::time::Instant::now() + config.poll_timeout.min(Duration::from_secs(device.expires_in));
    let (microsoft_token, microsoft_refresh_token) = loop {
        if std::time::Instant::now() >= deadline { return Err(AuthError::Timeout); }
        let response: TokenResponse = client.post(format!("{MS_BASE}/token"))
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", config.microsoft_client_id.as_str()),
                ("device_code", device.device_code.as_str()),
            ]).send()?.json()?;
        if let Some(token) = response.access_token { break (token, response.refresh_token); }
        match response.error.as_deref() {
            Some("authorization_pending") => thread::sleep(Duration::from_secs(device.interval.max(1))),
            Some("slow_down") => thread::sleep(Duration::from_secs(device.interval.saturating_add(5))),
            Some("authorization_declined") | Some("expired_token") => return Err(AuthError::Timeout),
            Some(error) => return Err(AuthError::InvalidResponse(format!("{error}: {}", response.error_description.unwrap_or_default()))),
            None => return Err(AuthError::InvalidResponse("token response did not contain an access token".into())),
        }
    };

    let xbl: Value = client.post(XBOX_USER_AUTH)
        .json(&json!({
            "Properties": {"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":format!("d={microsoft_token}")},
            "RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"
        })).send()?.error_for_status()?.json()?;
    let xbl_token = string_at(&xbl, &["Token"])?;
    let user_hash = string_at(&xbl, &["DisplayClaims","xui", "0", "uhs"])?;
    let xsts: Value = client.post(XBOX_XSTS)
        .json(&json!({
            "Properties":{"SandboxId":"RETAIL","UserTokens":[xbl_token]},
            "RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"
        })).send()?.error_for_status()?.json()?;
    let xsts_token = string_at(&xsts, &["Token"])?;
    let mc_login: Value = client.post(MC_LOGIN)
        .json(&json!({"identityToken":format!("XBL3.0 x={user_hash};{xsts_token}")}))
        .send()?.error_for_status()?.json()?;
    let mc_token = string_at(&mc_login, &["access_token"])?;

    let entitlements: Value = client.get(MC_ENTITLEMENTS)
        .bearer_auth(mc_token).send()?.error_for_status()?.json()?;
    let owns_game = entitlements.get("items").and_then(Value::as_array)
        .map(|items| items.iter().any(|item| {
            matches!(item.get("name").and_then(Value::as_str), Some("game_minecraft" | "product_minecraft"))
        })).unwrap_or(false);
    if !owns_game { return Err(AuthError::MissingEntitlement); }

    let profile: Value = client.get(MC_PROFILE)
        .bearer_auth(mc_token).send()?.error_for_status()?.json()?;
    let identity = AccountIdentity {
        provider: IdentityProvider::Microsoft,
        subject: string_at(&profile, &["id"] )?,
        display_name: string_at(&profile, &["name"] )?,
        uuid: string_at(&profile, &["id"] )?,
        xuid: xsts.get("DisplayClaims").and_then(|v| v.get("xui")).and_then(|v| v.get(0))
            .and_then(|v| v.get("xid")).and_then(Value::as_str).map(str::to_owned),
    };

    // Store the short-lived game token and rotating Microsoft refresh token in the OS vault.
    let vault_id = format!("minecraft-java:{}", identity.uuid);
    let entry = keyring::Entry::new("dev.elarumi.client", &vault_id)
        .map_err(|e| AuthError::Vault(e.to_string()))?;
    entry.set_password(&mc_token).map_err(|e| AuthError::Vault(e.to_string()))?;
    if let Some(refresh_token) = microsoft_refresh_token {
        let refresh_entry = keyring::Entry::new("dev.elarumi.client", &format!("microsoft-refresh:{}", identity.uuid))
            .map_err(|e| AuthError::Vault(e.to_string()))?;
        refresh_entry.set_password(&refresh_token).map_err(|e| AuthError::Vault(e.to_string()))?;
    }
    Ok(AuthenticatedAccount {
        identity,
        credential: CredentialHandle::from_vault_id(vault_id)?,
    })
}


/// Refreshes Microsoft/Xbox/Minecraft credentials before launch. Refresh tokens
/// rotate, so the newest value is written back to the OS credential vault.
pub fn refresh_minecraft_token(config: &AuthConfig, handle: &CredentialHandle) -> Result<String, AuthError> {
    if config.microsoft_client_id.trim().is_empty() { return Err(AuthError::NotConfigured); }
    let uuid = handle.vault_id().strip_prefix("minecraft-java:")
        .ok_or_else(|| AuthError::InvalidResponse("unexpected credential handle".into()))?;
    let refresh_entry = keyring::Entry::new("dev.elarumi.client", &format!("microsoft-refresh:{uuid}"))
        .map_err(|e| AuthError::Vault(e.to_string()))?;
    let refresh_token = refresh_entry.get_password().map_err(|e| AuthError::Vault(e.to_string()))?;
    let client = Client::builder().timeout(Duration::from_secs(25)).build()?;
    let response: TokenResponse = client.post(format!("{MS_BASE}/token"))
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", config.microsoft_client_id.as_str()),
            ("refresh_token", refresh_token.as_str()),
            ("scope", "XboxLive.signin offline_access"),
        ]).send()?.error_for_status()?.json()?;
    let microsoft_token = response.access_token
        .ok_or_else(|| AuthError::InvalidResponse("refresh response did not contain an access token".into()))?;
    if let Some(rotated) = response.refresh_token { refresh_entry.set_password(&rotated).map_err(|e| AuthError::Vault(e.to_string()))?; }

    let xbl: Value = client.post(XBOX_USER_AUTH)
        .json(&json!({
            "Properties": {"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":format!("d={microsoft_token}")},
            "RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"
        })).send()?.error_for_status()?.json()?;
    let xbl_token = string_at(&xbl, &["Token"])?;
    let user_hash = string_at(&xbl, &["DisplayClaims","xui", "0", "uhs"])?;
    let xsts: Value = client.post(XBOX_XSTS)
        .json(&json!({
            "Properties":{"SandboxId":"RETAIL","UserTokens":[xbl_token]},
            "RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"
        })).send()?.error_for_status()?.json()?;
    let xsts_token = string_at(&xsts, &["Token"])?;
    let mc_login: Value = client.post(MC_LOGIN)
        .json(&json!({"identityToken":format!("XBL3.0 x={user_hash};{xsts_token}")}))
        .send()?.error_for_status()?.json()?;
    let mc_token = string_at(&mc_login, &["access_token"])?;
    let entry = keyring::Entry::new("dev.elarumi.client", handle.vault_id())
        .map_err(|e| AuthError::Vault(e.to_string()))?;
    entry.set_password(&mc_token).map_err(|e| AuthError::Vault(e.to_string()))?;
    Ok(mc_token)
}

pub fn load_minecraft_token(handle: &CredentialHandle) -> Result<String, AuthError> {
    let entry = keyring::Entry::new("dev.elarumi.client", handle.vault_id())
        .map_err(|e| AuthError::Vault(e.to_string()))?;
    entry.get_password().map_err(|e| AuthError::Vault(e.to_string()))
}

pub fn remove_credentials(handle: &CredentialHandle) -> Result<(), AuthError> {
    let entry = keyring::Entry::new("dev.elarumi.client", handle.vault_id())
        .map_err(|e| AuthError::Vault(e.to_string()))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(error) => return Err(AuthError::Vault(error.to_string())),
    }
    if let Some(uuid) = handle.vault_id().strip_prefix("minecraft-java:") {
        let refresh = keyring::Entry::new("dev.elarumi.client", &format!("microsoft-refresh:{uuid}"))
            .map_err(|e| AuthError::Vault(e.to_string()))?;
        match refresh.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(error) => return Err(AuthError::Vault(error.to_string())),
        }
    }
    Ok(())
}

fn string_at(value: &Value, path: &[&str]) -> Result<String, AuthError> {
    let mut current = value;
    for key in path {
        current = if let Ok(index) = key.parse::<usize>() {
            current.get(index)
        } else {
            current.get(*key)
        }.ok_or_else(|| AuthError::InvalidResponse(format!("missing response field {key}")))?;
    }
    current.as_str().map(str::to_owned)
        .ok_or_else(|| AuthError::InvalidResponse(format!("invalid response field {}", path.join("."))))
}
