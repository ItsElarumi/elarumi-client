//! Local profile persistence. No network access is performed here.
use anyhow::{Context, Result};
use directories::ProjectDirs;
use elarumi_core::InstanceProfile;
use std::{fs, path::PathBuf};
pub fn data_dir() -> Result<PathBuf> {
    let dirs=ProjectDirs::from("dev","Elarumi","Elarumi Client").context("Could not resolve application data directory")?;
    let path=dirs.data_dir().to_path_buf(); fs::create_dir_all(&path)?; Ok(path)
}
fn profiles_path() -> Result<PathBuf> { Ok(data_dir()?.join("instances.json")) }
pub fn load_profiles() -> Result<Vec<InstanceProfile>> {
    let path=profiles_path()?; if !path.exists() { return Ok(Vec::new()); }
    let bytes=fs::read(&path).with_context(|| format!("Reading {}",path.display()))?;
    serde_json::from_slice(&bytes).context("Parsing local instance profiles")
}
pub fn save_profiles(profiles: &[InstanceProfile]) -> Result<()> {
    let path=profiles_path()?; let bytes=serde_json::to_vec_pretty(profiles)?;
    let temp=path.with_extension("json.tmp"); fs::write(&temp,bytes)?;
    fs::rename(&temp,&path).context("Atomically replacing profile database")?; Ok(())
}

use elarumi_core::ServerProfile;

fn servers_path() -> Result<PathBuf> { Ok(data_dir()?.join("servers.json")) }

pub fn load_servers() -> Result<Vec<ServerProfile>> {
    let path = servers_path()?;
    if !path.exists() { return Ok(Vec::new()); }
    let bytes = fs::read(&path).with_context(|| format!("Reading {}", path.display()))?;
    serde_json::from_slice(&bytes).context("Parsing saved server profiles")
}

pub fn save_servers(servers: &[ServerProfile]) -> Result<()> {
    let path = servers_path()?;
    let bytes = serde_json::to_vec_pretty(servers)?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, bytes)?;
    if path.exists() { fs::remove_file(&path)?; }
    fs::rename(&temp, &path).context("Replacing saved server profiles")?;
    Ok(())
}

/// Export only the selected instance metadata; game files and account tokens are never included.
pub fn export_profile(profile: &InstanceProfile, destination: &std::path::Path) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(profile)?;
    fs::write(destination, bytes).with_context(|| format!("Exporting profile to {}", destination.display()))
}

pub fn import_profile(source: &std::path::Path) -> Result<InstanceProfile> {
    let bytes = fs::read(source).with_context(|| format!("Reading profile from {}", source.display()))?;
    let profile: InstanceProfile = serde_json::from_slice(&bytes).context("Parsing imported profile")?;
    if profile.name.trim().is_empty() || profile.name.chars().count() > 64 {
        anyhow::bail!("Imported profile has an invalid name");
    }
    Ok(profile)
}

/// Creates a dated copy of local metadata before a potentially destructive operation.
pub fn backup_metadata() -> Result<PathBuf> {
    let root = data_dir()?;
    let backup = root.join("backups").join(chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string());
    fs::create_dir_all(&backup)?;
    for name in ["instances.json", "servers.json"] {
        let source = root.join(name);
        if source.is_file() { fs::copy(&source, backup.join(name))?; }
    }
    Ok(backup)
}


#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StoredAccount {
    pub provider: String,
    pub subject: String,
    pub display_name: String,
    pub uuid: String,
    pub xuid: Option<String>,
    pub credential_id: String,
}
fn account_path() -> Result<PathBuf> { Ok(data_dir()?.join("account.json")) }
pub fn load_account() -> Result<Option<StoredAccount>> {
    let path = account_path()?;
    if !path.exists() { return Ok(None); }
    let bytes = fs::read(path)?;
    Ok(Some(serde_json::from_slice(&bytes).context("Parsing saved account metadata")?))
}
pub fn save_account(account: &StoredAccount) -> Result<()> {
    let path = account_path()?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(account)?)?;
    if path.exists() { fs::remove_file(&path)?; }
    fs::rename(temporary, path)?;
    Ok(())
}
pub fn remove_account() -> Result<()> {
    let path = account_path()?;
    if path.exists() { fs::remove_file(path)?; }
    Ok(())
}
