//! Verified installation of Mojang-managed Java runtimes.
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use reqwest::blocking::Client;
use serde::Deserialize;
use sha1::{Digest, Sha1};
use thiserror::Error;

pub const JAVA_RUNTIME_INDEX_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const MAX_MANIFEST_BYTES: u64 = 8 * 1024 * 1024;
const MAX_RUNTIME_FILE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_RUNTIME_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum RuntimeInstallError {
    #[error("Unsupported host platform or architecture")]
    UnsupportedPlatform,
    #[error("Mojang runtime metadata request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("Runtime metadata is invalid: {0}")]
    InvalidMetadata(String),
    #[error("Runtime download failed integrity verification: {0}")]
    Integrity(String),
    #[error("Runtime installation failed: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaRuntimeInstallation {
    pub component: String,
    pub version: String,
    pub platform: String,
    pub root: PathBuf,
    pub executable: PathBuf,
    pub downloaded_bytes: u64,
    pub files_installed: usize,
}

#[derive(Debug, Deserialize)]
struct RuntimeTargetIndex {
    manifest: RuntimeArtifact,
    version: RuntimeVersion,
    availability: RuntimeAvailability,
}

#[derive(Debug, Deserialize)]
struct RuntimeAvailability {
    progress: u8,
}

#[derive(Debug, Deserialize)]
struct RuntimeVersion {
    name: String,
    released: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeArtifact {
    sha1: String,
    size: u64,
    url: String,
}

type RuntimeIndex = HashMap<String, HashMap<String, Vec<RuntimeTargetIndex>>>;

#[derive(Debug, Deserialize)]
struct RuntimeManifest {
    files: BTreeMap<String, RuntimeManifestEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum RuntimeManifestEntry {
    Directory,
    Link { target: String },
    File {
        #[serde(default)]
        executable: bool,
        downloads: RuntimeDownloads,
    },
}

#[derive(Debug, Deserialize)]
struct RuntimeDownloads {
    raw: RuntimeArtifact,
}

impl RuntimeArtifact {
    fn validate(&self, label: &str, max_size: u64) -> Result<(), RuntimeInstallError> {
        if self.size > max_size || self.sha1.len() != 40
            || !self.sha1.bytes().all(|b| b.is_ascii_hexdigit())
            || !is_mojang_https_url(&self.url)
        {
            return Err(RuntimeInstallError::InvalidMetadata(format!(
                "invalid size, SHA-1 or download URL for {label}"
            )));
        }
        Ok(())
    }
}

fn is_mojang_https_url(value: &str) -> bool {
    reqwest::Url::parse(value).ok().is_some_and(|url| {
        url.scheme() == "https"
            && url.host_str().is_some_and(|host| {
                host == "mojang.com" || host.ends_with(".mojang.com")
            })
    })
}

/// Returns the Mojang runtime-index key for this OS and CPU architecture.
pub fn host_runtime_platform() -> Result<&'static str, RuntimeInstallError> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Ok("windows-x64"),
        ("windows", "x86") => Ok("windows-x86"),
        ("windows", "aarch64") => Ok("windows-arm64"),
        ("macos", "x86_64") => Ok("mac-os"),
        ("macos", "aarch64") => Ok("mac-os-arm64"),
        ("linux", "x86_64") => Ok("linux"),
        ("linux", "x86") => Ok("linux-i386"),
        _ => Err(RuntimeInstallError::UnsupportedPlatform),
    }
}

/// Downloads and verifies the latest available Mojang runtime for a component
/// required by the selected Minecraft version. The completed runtime is kept
/// under `install_root/component/version` for later offline use.
pub fn install_java_runtime(
    component: &str,
    install_root: &Path,
) -> Result<JavaRuntimeInstallation, RuntimeInstallError> {
    install_java_runtime_for_platform(component, host_runtime_platform()?, install_root)
}

/// Explicit-platform variant, also useful for validating metadata selection.
pub fn install_java_runtime_for_platform(
    component: &str,
    platform: &str,
    install_root: &Path,
) -> Result<JavaRuntimeInstallation, RuntimeInstallError> {
    validate_segment(component, "runtime component")?;
    validate_segment(platform, "runtime platform")?;
    let component_root = install_root.join(platform).join(component);
    if let Some((version, root, executable)) = find_cached_runtime(&component_root)? {
        return Ok(JavaRuntimeInstallation {
            component: component.to_owned(),
            version,
            platform: platform.to_owned(),
            root,
            executable,
            downloaded_bytes: 0,
            files_installed: 0,
        });
    }

    let client = Client::builder()
        .user_agent("ElarumiClient/0.1 (Java runtime installer)")
        .timeout(std::time::Duration::from_secs(60))
        .build()?;

    let index: RuntimeIndex = client
        .get(JAVA_RUNTIME_INDEX_URL)
        .send()?
        .error_for_status()?
        .json()?;
    let targets = index
        .get(platform)
        .and_then(|components| components.get(component))
        .ok_or_else(|| RuntimeInstallError::InvalidMetadata(format!(
            "Mojang does not publish {component} for {platform}"
        )))?;
    let target = targets
        .iter()
        .filter(|candidate| candidate.availability.progress == 100)
        .max_by(|a, b| a.version.released.cmp(&b.version.released))
        .ok_or_else(|| RuntimeInstallError::InvalidMetadata(format!(
            "no complete runtime is available for {component} on {platform}"
        )))?;

    validate_segment(&target.version.name, "runtime version")?;
    target.manifest.validate("runtime manifest", MAX_MANIFEST_BYTES)?;
    let manifest_bytes = download_verified_bytes(&client, &target.manifest, MAX_MANIFEST_BYTES)?;
    let manifest: RuntimeManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| RuntimeInstallError::InvalidMetadata(error.to_string()))?;

    let destination = component_root.join(&target.version.name);
    if let Some(executable) = find_runtime_executable(&destination) {
        return Ok(JavaRuntimeInstallation {
            component: component.to_owned(),
            version: target.version.name.clone(),
            platform: platform.to_owned(),
            root: destination,
            executable,
            downloaded_bytes: 0,
            files_installed: 0,
        });
    }

    let parent = destination.parent().ok_or_else(|| {
        RuntimeInstallError::InvalidMetadata("runtime destination has no parent".into())
    })?;
    fs::create_dir_all(parent)?;
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)
        .unwrap_or_default().as_nanos();
    let staging = parent.join(format!(".staging-{}-{nonce}", std::process::id()));
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    fs::create_dir_all(&staging)?;

    let result = install_manifest_files(&client, &manifest, &staging);
    let (downloaded_bytes, files_installed) = match result {
        Ok(result) => result,
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    };
    let executable = match find_runtime_executable(&staging) {
        Some(executable) => executable,
        None => {
            let _ = fs::remove_dir_all(&staging);
            return Err(RuntimeInstallError::InvalidMetadata(
                "runtime manifest did not produce a Java executable".into()
            ));
        }
    };
    if destination.exists() {
        fs::remove_dir_all(&destination)?;
    }
    fs::rename(&staging, &destination)?;
    let executable = destination.join(executable.strip_prefix(&staging).map_err(|_| {
        RuntimeInstallError::InvalidMetadata("runtime executable escaped staging directory".into())
    })?);

    Ok(JavaRuntimeInstallation {
        component: component.to_owned(),
        version: target.version.name.clone(),
        platform: platform.to_owned(),
        root: destination,
        executable,
        downloaded_bytes,
        files_installed,
    })
}

fn install_manifest_files(
    client: &Client,
    manifest: &RuntimeManifest,
    root: &Path,
) -> Result<(u64, usize), RuntimeInstallError> {
    let mut total_bytes = 0u64;
    let mut file_count = 0usize;
    let mut links = Vec::new();

    for (relative, entry) in &manifest.files {
        let path = safe_runtime_path(root, relative)?;
        match entry {
            RuntimeManifestEntry::Directory => fs::create_dir_all(&path)?,
            RuntimeManifestEntry::Link { target } => links.push((relative.clone(), target.clone())),
            RuntimeManifestEntry::File { executable, downloads } => {
                downloads.raw.validate(relative, MAX_RUNTIME_FILE_BYTES)?;
                total_bytes = total_bytes.checked_add(downloads.raw.size).ok_or_else(|| {
                    RuntimeInstallError::InvalidMetadata("runtime size overflow".into())
                })?;
                if total_bytes > MAX_RUNTIME_TOTAL_BYTES {
                    return Err(RuntimeInstallError::InvalidMetadata(
                        "runtime exceeds the 2 GiB installation safety limit".into()
                    ));
                }
                let bytes = download_verified_bytes(client, &downloads.raw, MAX_RUNTIME_FILE_BYTES)?;
                if bytes.len() as u64 != downloads.raw.size {
                    return Err(RuntimeInstallError::Integrity(format!("unexpected size for {relative}")));
                }
                let parent = path.parent().ok_or_else(|| {
                    RuntimeInstallError::InvalidMetadata(format!("invalid parent for {relative}"))
                })?;
                fs::create_dir_all(parent)?;
                let mut file = fs::File::create(&path)?;
                file.write_all(&bytes)?;
                file.sync_all()?;
                #[cfg(unix)]
                if *executable {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
                }
                file_count += 1;
            }
        }
    }

    for (relative, target) in links {
        let link_path = safe_runtime_path(root, &relative)?;
        let parent = Path::new(&relative).parent().unwrap_or_else(|| Path::new(""));
        let resolved = normalize_link_target(parent, Path::new(&target))?;
        let resolved_text = resolved.to_string_lossy().replace('\\', "/");
        let target_path = safe_runtime_path(root, &resolved_text)?;
        if !target_path.is_file() {
            return Err(RuntimeInstallError::InvalidMetadata(format!(
                "runtime link target is missing or not a file: {relative}"
            )));
        }
        let link_parent = link_path.parent().ok_or_else(|| {
            RuntimeInstallError::InvalidMetadata(format!("invalid link parent: {relative}"))
        })?;
        fs::create_dir_all(link_parent)?;
        #[cfg(unix)]
        {
            let relative_target = relative_path(
                Path::new(&relative).parent().unwrap_or_else(|| Path::new("")),
                &resolved,
            )?;
            std::os::unix::fs::symlink(relative_target, &link_path)?;
        }
        #[cfg(windows)]
        {
            fs::copy(&target_path, &link_path)?;
        }
        #[cfg(not(any(unix, windows)))]
        {
            fs::copy(&target_path, &link_path)?;
        }
    }

    Ok((total_bytes, file_count))
}

fn normalize_link_target(parent: &Path, target: &Path) -> Result<PathBuf, RuntimeInstallError> {
    if target.as_os_str().is_empty() || target.to_string_lossy().contains('\\') {
        return Err(RuntimeInstallError::InvalidMetadata(
            "invalid runtime link target".into()
        ));
    }
    let mut normalized = PathBuf::new();
    for component in parent.join(target).components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err(RuntimeInstallError::InvalidMetadata(
                        "runtime link target escapes installation directory".into()
                    ));
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(RuntimeInstallError::InvalidMetadata(
                    "runtime link target must be relative".into()
                ));
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(RuntimeInstallError::InvalidMetadata("empty runtime link target".into()));
    }
    Ok(normalized)
}

#[cfg(unix)]
fn relative_path(from: &Path, to: &Path) -> Result<PathBuf, RuntimeInstallError> {
    let from_parts: Vec<_> = from.components().collect();
    let to_parts: Vec<_> = to.components().collect();
    let common = from_parts.iter().zip(&to_parts).take_while(|(a, b)| a == b).count();
    let mut relative = PathBuf::new();
    for _ in common..from_parts.len() {
        relative.push("..");
    }
    for part in &to_parts[common..] {
        relative.push(part.as_os_str());
    }
    if relative.as_os_str().is_empty() {
        return Err(RuntimeInstallError::InvalidMetadata("runtime link points to itself".into()));
    }
    Ok(relative)
}

fn safe_runtime_path(root: &Path, relative: &str) -> Result<PathBuf, RuntimeInstallError> {
    if relative.is_empty() || relative.contains('\\') || relative.contains('\0') || relative.contains(':') {
        return Err(RuntimeInstallError::InvalidMetadata("invalid runtime path".into()));
    }
    let path = Path::new(relative);
    if path.is_absolute() || path.components().any(|component| {
        !matches!(component, Component::Normal(_))
    }) {
        return Err(RuntimeInstallError::InvalidMetadata(format!(
            "runtime path escapes installation directory: {relative}"
        )));
    }
    Ok(root.join(path))
}

fn validate_segment(value: &str, label: &str) -> Result<(), RuntimeInstallError> {
    if value.is_empty() || value == "." || value == ".."
        || !value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return Err(RuntimeInstallError::InvalidMetadata(format!("invalid {label}")));
    }
    Ok(())
}

fn download_verified_bytes(
    client: &Client,
    artifact: &RuntimeArtifact,
    max_size: u64,
) -> Result<Vec<u8>, RuntimeInstallError> {
    artifact.validate("download", max_size)?;
    let mut response = client.get(&artifact.url).send()?.error_for_status()?;
    if !is_mojang_https_url(response.url().as_str()) {
        return Err(RuntimeInstallError::InvalidMetadata(
            "runtime download redirected outside Mojang's HTTPS hosts".into()
        ));
    }
    if response.content_length().is_some_and(|length| length != artifact.size) {
        return Err(RuntimeInstallError::Integrity("Content-Length did not match metadata".into()));
    }
    let mut bytes = Vec::with_capacity(artifact.size.min(8 * 1024 * 1024) as usize);
    response.take(artifact.size + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != artifact.size {
        return Err(RuntimeInstallError::Integrity("downloaded size did not match metadata".into()));
    }
    let digest = format!("{:x}", Sha1::digest(&bytes));
    if !digest.eq_ignore_ascii_case(&artifact.sha1) {
        return Err(RuntimeInstallError::Integrity("SHA-1 mismatch".into()));
    }
    Ok(bytes)
}

fn find_cached_runtime(
    component_root: &Path,
) -> Result<Option<(String, PathBuf, PathBuf)>, RuntimeInstallError> {
    if !component_root.is_dir() {
        return Ok(None);
    }
    let mut candidates = Vec::new();
    for entry in fs::read_dir(component_root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let root = entry.path();
        let Some(executable) = find_runtime_executable(&root) else {
            continue;
        };
        if super::inspect_java(executable.clone()).is_none() {
            continue;
        }
        let version = entry.file_name().to_string_lossy().into_owned();
        let modified = entry.metadata()?.modified().unwrap_or(UNIX_EPOCH);
        candidates.push((modified, version, root, executable));
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(candidates.pop().map(|(_, version, root, executable)| {
        (version, root, executable)
    }))
}

fn find_runtime_executable(root: &Path) -> Option<PathBuf> {
    [
        root.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" }),
        root.join("Contents/Home/bin/java"),
        root.join("java.exe"),
        root.join("java"),
    ].into_iter().find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_paths_reject_traversal_and_absolute_paths() {
        let root = Path::new("runtime");
        for unsafe_path in ["../escape", "/absolute", "bin/../../escape", "C:/escape", "bin\\java"] {
            assert!(safe_runtime_path(root, unsafe_path).is_err(), "{unsafe_path}");
        }
    }

    #[test]
    fn runtime_paths_accept_nested_relative_paths() {
        let path = safe_runtime_path(Path::new("runtime"), "bin/java").unwrap();
        assert!(path.ends_with(Path::new("runtime/bin/java")));
    }

    #[test]
    fn component_names_are_restricted_to_safe_segments() {
        assert!(validate_segment("java-runtime-gamma", "component").is_ok());
        assert!(validate_segment("../outside", "component").is_err());
    }

    #[test]
    fn only_https_mojang_hosts_are_allowed() {
        assert!(is_mojang_https_url("https://piston-meta.mojang.com/file"));
        assert!(!is_mojang_https_url("http://piston-meta.mojang.com/file"));
        assert!(!is_mojang_https_url("https://example.com/file"));
    }

    #[test]
    fn runtime_manifest_entries_deserialize_by_type() {
        let manifest: RuntimeManifest = serde_json::from_str(
            r#"{"files":{"bin":{"type":"directory"},"bin/java":{"type":"file","executable":true,"downloads":{"raw":{"sha1":"0000000000000000000000000000000000000000","size":1,"url":"https://launcher.mojang.com/java"}}},"bin/javaw":{"type":"link","target":"java" }}}"#
        ).unwrap();
        assert!(matches!(manifest.files.get("bin"), Some(RuntimeManifestEntry::Directory)));
        assert!(matches!(manifest.files.get("bin/java"), Some(RuntimeManifestEntry::File { executable: true, .. })));
        assert!(matches!(manifest.files.get("bin/javaw"), Some(RuntimeManifestEntry::Link { target }) if target == "java"));
    }

    #[test]
    fn runtime_link_targets_may_resolve_inside_but_not_outside_root() {
        assert_eq!(
            normalize_link_target(Path::new("bin"), Path::new("../lib/java")).unwrap(),
            PathBuf::from("lib/java")
        );
        assert!(normalize_link_target(Path::new("bin"), Path::new("../../outside")).is_err());
        assert!(normalize_link_target(Path::new("bin"), Path::new("/outside")).is_err());
    }
}
