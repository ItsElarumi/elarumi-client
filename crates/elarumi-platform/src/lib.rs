//! Edition-specific capabilities, local runtime discovery and official game metadata.
use std::{
    collections::HashSet,
    env,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use elarumi_core::Edition;
use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    DiscoverLocalInstall,
    ManageProfiles,
    InstallCommunityContent,
    LaunchGame,
    ServerAdministration,
}

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("Capability is not implemented for {0}")]
    NotImplemented(Edition),
    #[error("Could not retrieve official Minecraft version metadata: {0}")]
    MetadataRequest(#[from] reqwest::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaInstallation {
    /// Path to the Java executable, not the Java home directory.
    pub executable: PathBuf,
    /// Parsed runtime version, when the vendor reports a recognisable version.
    pub version: Option<String>,
    /// Combined output from `java -version`, useful for diagnostics.
    pub version_output: String,
}

/// Official Mojang version manifest endpoint. Requests are only made when a
/// caller explicitly invokes `fetch_java_version_manifest`.
pub const JAVA_VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<GameVersion>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct GameVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
    pub sha1: String,
    #[serde(rename = "complianceLevel", default)]
    pub compliance_level: u8,
}

/// Fetch the official Mojang Java Edition version manifest over HTTPS.
/// The fixed endpoint prevents callers from redirecting this client to an
/// arbitrary metadata host. No game files are downloaded by this function.
pub fn fetch_java_version_manifest() -> Result<VersionManifest, PlatformError> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("ElarumiClient/", env!("CARGO_PKG_VERSION")))
        .build()?;
    let manifest = client
        .get(JAVA_VERSION_MANIFEST_URL)
        .send()?
        .error_for_status()?
        .json::<VersionManifest>()?;
    Ok(manifest)
}

pub fn supports(edition: Edition, capability: Capability) -> bool {
    match (edition, capability) {
        (_, Capability::ManageProfiles | Capability::DiscoverLocalInstall) => true,
        (Edition::Java, Capability::InstallCommunityContent) => true,
        (Edition::Bedrock, Capability::InstallCommunityContent) => false,
        (_, Capability::LaunchGame | Capability::ServerAdministration) => false,
    }
}

/// Find Java runtimes already installed on this machine.
///
/// This function only inspects local paths and executes each discovered Java
/// binary with `-version`. It never downloads, installs, or modifies runtimes.
pub fn discover_java_installations() -> Vec<JavaInstallation> {
    let mut candidates = Vec::new();

    if let Some(home) = env::var_os("JAVA_HOME") {
        candidates.push(java_executable(Path::new(&home)));
    }

    if let Some(path_value) = env::var_os("PATH") {
        for directory in env::split_paths(&path_value) {
            candidates.push(directory.join(java_binary_name()));
        }
    }

    candidates.extend(common_java_paths());

    let mut seen = HashSet::new();
    let mut installations = Vec::new();
    for candidate in candidates {
        let identity = candidate.canonicalize().unwrap_or(candidate);
        if !seen.insert(identity.clone()) || !identity.is_file() {
            continue;
        }
        if let Some(installation) = inspect_java(identity) {
            installations.push(installation);
        }
    }

    installations.sort_by(|a, b| a.executable.cmp(&b.executable));
    installations
}

fn java_binary_name() -> &'static str {
    if cfg!(windows) { "java.exe" } else { "java" }
}

fn java_executable(home: &Path) -> PathBuf {
    home.join("bin").join(java_binary_name())
}

fn common_java_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if cfg!(windows) {
        for root in [
            r"C:\Program Files\Java",
            r"C:\Program Files\Eclipse Adoptium",
            r"C:\Program Files\Microsoft",
        ] {
            if let Ok(entries) = std::fs::read_dir(root) {
                paths.extend(entries.flatten().map(|entry| java_executable(&entry.path())));
            }
        }
    } else if cfg!(target_os = "macos") {
        if let Ok(entries) = std::fs::read_dir("/Library/Java/JavaVirtualMachines") {
            paths.extend(entries.flatten().map(|entry| {
                entry.path().join("Contents/Home/bin").join("java")
            }));
        }
    } else {
        for path in [
            "/usr/bin/java",
            "/usr/local/bin/java",
            "/usr/lib/jvm/default-java/bin/java",
        ] {
            paths.push(PathBuf::from(path));
        }
        if let Ok(entries) = std::fs::read_dir("/usr/lib/jvm") {
            paths.extend(entries.flatten().map(|entry| java_executable(&entry.path())));
        }
    }
    paths
}

fn inspect_java(executable: PathBuf) -> Option<JavaInstallation> {
    let output = Command::new(&executable).arg("-version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let mut combined = String::from_utf8_lossy(&output.stderr).into_owned();
    if combined.trim().is_empty() {
        combined = String::from_utf8_lossy(&output.stdout).into_owned();
    }
    let version = parse_java_version(&combined);
    Some(JavaInstallation {
        executable,
        version,
        version_output: combined.trim().to_owned(),
    })
}

/// Parse common Oracle/OpenJDK version strings, including legacy 1.8 format.
pub fn parse_java_version(output: &str) -> Option<String> {
    for line in output.lines() {
        let line = line.trim();
        if !(line.contains("version") || line.starts_with("openjdk ")) {
            continue;
        }
        let token = line.split_whitespace().find(|part| {
            part.chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit() || c == '"')
        })?;
        let version = token.trim_matches('"').trim_matches(',');
        if !version.is_empty() {
            return Some(version.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_openjdk_version() {
        assert_eq!(
            parse_java_version("openjdk 21.0.2 2024-01-16"),
            Some("21.0.2".to_owned())
        );
    }

    #[test]
    fn parses_legacy_java_version() {
        assert_eq!(
            parse_java_version("java version \"1.8.0_402\""),
            Some("1.8.0_402".to_owned())
        );
    }

    #[test]
    fn ignores_unrecognised_output() {
        assert_eq!(parse_java_version("Java runtime unavailable"), None);
    }

    #[test]
    fn parses_official_manifest_shape() {
        let json = r#"{
            "latest":{"release":"1.21.4","snapshot":"24w14a"},
            "versions":[{
                "id":"1.21.4",
                "type":"release",
                "url":"https://piston-meta.mojang.com/v1/packages/example/version.json",
                "time":"2024-12-03T00:00:00+00:00",
                "releaseTime":"2024-12-03T00:00:00+00:00",
                "sha1":"0123456789012345678901234567890123456789",
                "complianceLevel":1
            }]
        }"#;
        let manifest: VersionManifest = serde_json::from_str(json).unwrap();
        assert_eq!(manifest.latest.release, "1.21.4");
        assert_eq!(manifest.versions[0].kind, "release");
        assert_eq!(manifest.versions[0].compliance_level, 1);
    }
}
