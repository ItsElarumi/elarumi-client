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
    Ok(serde_json::from_slice(&bytes).context("Parsing local instance profiles")?)
}
pub fn save_profiles(profiles: &[InstanceProfile]) -> Result<()> {
    let path=profiles_path()?; let bytes=serde_json::to_vec_pretty(profiles)?;
    let temp=path.with_extension("json.tmp"); fs::write(&temp,bytes)?;
    fs::rename(&temp,&path).context("Atomically replacing profile database")?; Ok(())
}
