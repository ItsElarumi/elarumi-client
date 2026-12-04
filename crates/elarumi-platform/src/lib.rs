//! Edition-specific capabilities, local runtime discovery and official game metadata.
mod java_runtime;
pub use java_runtime::{host_runtime_platform, install_java_runtime, install_java_runtime_for_platform, JavaRuntimeInstallation, RuntimeInstallError, JAVA_RUNTIME_INDEX_URL};

use std::{
    collections::{HashMap, HashSet},
    env,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use elarumi_core::Edition;
use serde::Deserialize;
use sha1::Digest;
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
    #[error("Downloaded file failed integrity verification: {0}")]
    Integrity(String),
    #[error("Official metadata is invalid: {0}")]
    InvalidMetadata(String),
    #[error("Local file operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("Native archive error: {0}")]
    Archive(String),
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
    let client = metadata_http_client()?;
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


/// Metadata for one official Java Edition version.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct VersionDetails {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(rename = "javaVersion")]
    pub java_version: Option<JavaRequirement>,
    pub downloads: VersionDownloads,
    #[serde(default, rename = "assetIndex")]
    pub asset_index: Option<AssetIndexReference>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub libraries: Vec<LibraryEntry>,
    #[serde(default)]
    pub arguments: Option<VersionArguments>,
    #[serde(default, rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub logging: Option<LoggingMetadata>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct LoggingMetadata {
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct LoggingClient {
    pub argument: String,
    pub file: DownloadArtifact,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct JavaRequirement {
    pub component: String,
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct VersionDownloads {
    pub client: DownloadArtifact,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct DownloadArtifact {
    pub sha1: String,
    pub size: u64,
    pub url: String,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct VersionArguments {
    #[serde(default)]
    pub game: Vec<ArgumentEntry>,
    #[serde(default)]
    pub jvm: Vec<ArgumentEntry>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum ArgumentEntry {
    Plain(String),
    Conditional(ConditionalArgument),
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ConditionalArgument {
    pub rules: Vec<ArgumentRule>,
    pub value: ArgumentValue,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum ArgumentValue {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ArgumentRule {
    pub action: String,
    #[serde(default)]
    pub os: Option<ArgumentOs>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ArgumentOs {
    pub name: Option<String>,
    pub arch: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchVariables {
    pub values: HashMap<String, String>,
    pub features: HashMap<String, bool>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct AssetIndexReference {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct LibraryEntry {
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Option<Vec<LibraryRule>>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub extract: Option<LibraryExtract>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct LibraryExtract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<DownloadArtifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, DownloadArtifact>>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct LibraryRule {
    pub action: String,
    #[serde(default)]
    pub os: Option<LibraryRuleOs>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct LibraryRuleOs {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DependencyInstallSummary {
    pub libraries_downloaded: usize,
    pub native_libraries_downloaded: usize,
    pub assets_downloaded: usize,
    pub bytes_downloaded: u64,
    pub logging_configuration: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedDownload {
    pub path: PathBuf,
    pub size: u64,
    pub sha1: String,
    pub sha256: String,
}

/// Retrieve and verify a version JSON document against the SHA-1 published in
/// the official version manifest. Metadata URLs are restricted to Mojang hosts.
pub fn fetch_java_version_details(
    version: &GameVersion,
) -> Result<VersionDetails, PlatformError> {
    validate_sha1(&version.sha1)?;
    validate_mojang_url(&version.url, &["piston-meta.mojang.com", "launchermeta.mojang.com"])?;
    let client = metadata_http_client()?;
    let bytes = client.get(&version.url).send()?.error_for_status()?.bytes()?;
    let actual_sha1 = format!("{:x}", sha1::Sha1::digest(&bytes));
    if !actual_sha1.eq_ignore_ascii_case(&version.sha1) {
        return Err(PlatformError::Integrity(format!(
            "Version metadata SHA-1 mismatch for {}",
            version.id
        )));
    }
    let details: VersionDetails = serde_json::from_slice(&bytes)
        .map_err(|error| PlatformError::InvalidMetadata(error.to_string()))?;
    if details.id != version.id {
        return Err(PlatformError::InvalidMetadata(
            "Version metadata ID does not match manifest entry".into(),
        ));
    }
    validate_mojang_url(
        &details.downloads.client.url,
        &["piston-data.mojang.com"],
    )?;
    validate_sha1(&details.downloads.client.sha1)?;
    Ok(details)
}

/// Download the official client JAR into the caller-selected instance directory.
/// The partial file is never promoted unless both expected size and SHA-1 match.
/// A SHA-256 digest is also calculated and returned for local release records.
pub fn download_verified_client(
    artifact: &DownloadArtifact,
    destination: &Path,
) -> Result<VerifiedDownload, PlatformError> {
    download_verified_artifact(artifact, destination, &["piston-data.mojang.com"])
}

fn download_verified_artifact(
    artifact: &DownloadArtifact,
    destination: &Path,
    allowed_hosts: &[&str],
) -> Result<VerifiedDownload, PlatformError> {
    validate_mojang_url(&artifact.url, allowed_hosts)?;
    validate_sha1(&artifact.sha1)?;
    if artifact.size == 0 || artifact.size > 1_073_741_824 {
        return Err(PlatformError::InvalidMetadata(
            "Client artifact size is outside the accepted 1 GiB limit".into(),
        ));
    }
    let parent = destination.parent().ok_or_else(|| {
        PlatformError::InvalidMetadata("Destination must have a parent directory".into())
    })?;
    std::fs::create_dir_all(parent)?;
    if destination.exists() {
        if file_matches(destination, artifact)? {
            return hash_existing_download(destination, artifact);
        }
        std::fs::remove_file(destination)?;
    }
    let mut partial_name = destination.as_os_str().to_os_string();
    partial_name.push(".part");
    let partial = PathBuf::from(partial_name);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&partial)?;

    let result = (|| {
        use std::io::{Read, Write};
        let mut response = metadata_http_client()?
            .get(&artifact.url)
            .send()?
            .error_for_status()?;
        let mut sha1 = sha1::Sha1::new();
        let mut sha256 = sha2::Sha256::new();
        let mut total = 0_u64;
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let read = response.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            total = total.saturating_add(read as u64);
            if total > artifact.size {
                return Err(PlatformError::Integrity(
                    "Downloaded client exceeds the published size".into(),
                ));
            }
            sha1.update(&buffer[..read]);
            sha256.update(&buffer[..read]);
            file.write_all(&buffer[..read])?;
        }
        file.sync_all()?;
        let actual_sha1 = format!("{:x}", sha1.finalize());
        let actual_sha256 = format!("{:x}", sha256.finalize());
        if total != artifact.size || !actual_sha1.eq_ignore_ascii_case(&artifact.sha1) {
            return Err(PlatformError::Integrity(
                "Downloaded client size or SHA-1 does not match Mojang metadata".into(),
            ));
        }
        drop(file);
        std::fs::rename(&partial, destination)?;
        Ok(VerifiedDownload {
            path: destination.to_path_buf(),
            size: total,
            sha1: actual_sha1,
            sha256: actual_sha256,
        })
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionInstallResult {
    pub details: VersionDetails,
    pub download: VerifiedDownload,
    pub dependencies: DependencyInstallSummary,
}

/// Fetch the selected release metadata and store its verified client JAR beneath
/// the supplied Elarumi-managed root directory.
pub fn download_official_client_version(
    version: &GameVersion,
    install_root: &Path,
) -> Result<VersionInstallResult, PlatformError> {
    if version.id.is_empty()
        || version.id == "."
        || version.id == ".."
        || !version
            .id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || ".-_".contains(character))
    {
        return Err(PlatformError::InvalidMetadata(
            "Version ID contains unsafe path characters".into(),
        ));
    }
    let details = fetch_java_version_details(version)?;
    let version_dir = install_root.join(&version.id);
    let destination = version_dir.join(format!("{}.jar", version.id));
    let download = download_verified_client(&details.downloads.client, &destination)?;
    let dependencies = install_version_dependencies(&details, install_root)?;
    Ok(VersionInstallResult { details, download, dependencies })
}


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaLaunchPlan {
    pub executable: PathBuf,
    pub working_directory: PathBuf,
    pub arguments: Vec<std::ffi::OsString>,
    pub classpath: std::ffi::OsString,
    pub required_java_major: Option<u32>,
}

/// Build the verified Java classpath and a safe process argument prefix.
/// This does not spawn the game; Microsoft authentication and game argument
/// substitution must be completed before process execution is enabled.
pub fn prepare_java_launch_plan(
    details: &VersionDetails,
    java: &JavaInstallation,
    client_jar: &Path,
    libraries_root: &Path,
    working_directory: &Path,
    variables: &LaunchVariables,
) -> Result<JavaLaunchPlan, PlatformError> {
    if details.main_class.trim().is_empty() || details.main_class.contains(char::from(0)) {
        return Err(PlatformError::InvalidMetadata("Invalid Java main class".into()));
    }
    let required_major = details.java_version.as_ref().map(|requirement| requirement.major_version);
    if let Some(required) = required_major {
        let actual = java.version.as_deref().and_then(parse_java_major_version).ok_or_else(|| {
            PlatformError::InvalidMetadata("Could not determine the installed Java major version".into())
        })?;
        if actual != required {
            return Err(PlatformError::InvalidMetadata(format!(
                "Minecraft {} requires Java {}, but {} was detected",
                details.id, required, actual
            )));
        }
    }
    let classpath = build_java_classpath(details, client_jar, libraries_root)?;
    let mut resolved_variables = variables.clone();
    resolved_variables.values.insert("classpath".into(), classpath.to_string_lossy().into_owned());
    resolved_variables.values.entry("library_directory".into()).or_insert_with(|| libraries_root.to_string_lossy().into_owned());
    let mut arguments = if let Some(version_arguments) = &details.arguments {
        resolve_argument_entries(&version_arguments.jvm, &resolved_variables)?
            .into_iter().map(std::ffi::OsString::from).collect::<Vec<_>>()
    } else {
        vec![std::ffi::OsString::from("-cp"), classpath.clone()]
    };
    if let Some(logging) = details.logging.as_ref().and_then(|metadata| metadata.client.as_ref()) {
        let configured_path = resolved_variables.values.get("path").ok_or_else(|| {
            PlatformError::InvalidMetadata("Missing launch variable: path (verified logging configuration)".into())
        })?;
        let configured_path = PathBuf::from(configured_path);
        if !file_matches(&configured_path, &logging.file)? {
            return Err(PlatformError::Integrity("Logging configuration is missing or failed verification".into()));
        }
        arguments.push(std::ffi::OsString::from(resolve_placeholders(&logging.argument, &resolved_variables)?));
    }
    arguments.push(std::ffi::OsString::from(&details.main_class));
    if let Some(version_arguments) = &details.arguments {
        arguments.extend(
            resolve_argument_entries(&version_arguments.game, &resolved_variables)?
                .into_iter().map(std::ffi::OsString::from),
        );
    } else if let Some(legacy) = &details.minecraft_arguments {
        for argument in tokenize_legacy_arguments(legacy)? {
            arguments.push(std::ffi::OsString::from(resolve_placeholders(&argument, &resolved_variables)?));
        }
    }
    if !working_directory.is_dir() {
        return Err(PlatformError::InvalidMetadata("Game working directory does not exist".into()));
    }
    Ok(JavaLaunchPlan {
        executable: java.executable.clone(),
        working_directory: working_directory.to_path_buf(),
        arguments: std::mem::take(&mut arguments),
        classpath,
        required_java_major: required_major,
    })
}


/// Tokenize legacy Mojang arguments without invoking a shell.
pub fn tokenize_legacy_arguments(input: &str) -> Result<Vec<String>, PlatformError> {
    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    let mut characters = input.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\\' && quote.is_some() {
            let next = characters.peek().copied();
            if next == quote || next == Some('\\') {
                token.push(characters.next().expect("peeked character exists"));
            } else {
                // A backslash before an ordinary character is a Windows path
                // separator, not an escape sequence.
                token.push('\\');
            }
            started = true;
            continue;
        }
        if character == '\'' || character == '"' {
            match quote {
                Some(active) if active == character => quote = None,
                None => quote = Some(character),
                _ => token.push(character),
            }
            started = true;
            continue;
        }
        if character.is_whitespace() && quote.is_none() {
            if started {
                tokens.push(std::mem::take(&mut token));
                started = false;
            }
        } else {
            token.push(character);
            started = true;
        }
    }
    if quote.is_some() {
        return Err(PlatformError::InvalidMetadata("Malformed quoting in legacy minecraftArguments".into()));
    }
    if started { tokens.push(token); }
    Ok(tokens)
}

pub fn resolve_argument_entries(
    entries: &[ArgumentEntry],
    variables: &LaunchVariables,
) -> Result<Vec<String>, PlatformError> {
    let mut resolved = Vec::new();
    for entry in entries {
        let values: Vec<&str> = match entry {
            ArgumentEntry::Plain(value) => vec![value.as_str()],
            ArgumentEntry::Conditional(conditional) => {
                if argument_rules_allow(&conditional.rules, variables) {
                    match &conditional.value {
                        ArgumentValue::One(value) => vec![value.as_str()],
                        ArgumentValue::Many(values) => values.iter().map(String::as_str).collect(),
                    }
                } else {
                    Vec::new()
                }
            }
        };
        for value in values {
            resolved.push(resolve_placeholders(value, variables)?);
        }
    }
    Ok(resolved)
}

fn resolve_placeholders(
    input: &str,
    variables: &LaunchVariables,
) -> Result<String, PlatformError> {
    let mut output = String::new();
    let mut remaining = input;
    while let Some(start) = remaining.find("${") {
        output.push_str(&remaining[..start]);
        let after = &remaining[start + 2..];
        let end = after.find('}').ok_or_else(|| {
            PlatformError::InvalidMetadata("Unclosed launch argument placeholder".into())
        })?;
        let key = &after[..end];
        let value = variables.values.get(key).ok_or_else(|| {
            PlatformError::InvalidMetadata(format!("Missing launch variable: {key}"))
        })?;
        if value.contains(char::from(0)) {
            return Err(PlatformError::InvalidMetadata("Launch variable contains a NUL byte".into()));
        }
        output.push_str(value);
        remaining = &after[end + 1..];
    }
    output.push_str(remaining);
    Ok(output)
}

fn argument_rules_allow(rules: &[ArgumentRule], variables: &LaunchVariables) -> bool {
    let mut allowed = false;
    for rule in rules {
        if !argument_rule_matches(rule, variables) {
            continue;
        }
        allowed = rule.action == "allow";
    }
    allowed
}

fn argument_rule_matches(rule: &ArgumentRule, variables: &LaunchVariables) -> bool {
    if let Some(os) = &rule.os {
        let current_os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" };
        if os.name.as_deref().is_some_and(|name| name != current_os) {
            return false;
        }
        if let Some(arch) = os.arch.as_deref() {
            let current_arch = match std::env::consts::ARCH {
                "x86_64" => "x86_64",
                "x86" => "x86",
                "aarch64" => "arm64",
                other => other,
            };
            if arch != current_arch {
                return false;
            }
        }
        // Mojang uses regex expressions for OS-version matching. Until that
        // matcher is implemented, fail closed rather than applying the rule
        // to an OS version it may not target.
        if os.version.is_some() {
            return false;
        }
    }
    if let Some(features) = &rule.features {
        for (feature, expected) in features {
            if variables.features.get(feature).copied().unwrap_or(false) != *expected {
                return false;
            }
        }
    }
    true
}

pub fn build_java_classpath(
    details: &VersionDetails,
    client_jar: &Path,
    libraries_root: &Path,
) -> Result<std::ffi::OsString, PlatformError> {
    let client_artifact = &details.downloads.client;
    if !file_matches(client_jar, client_artifact)? {
        return Err(PlatformError::Integrity("Client JAR is missing or failed verification".into()));
    }
    let mut entries = vec![client_jar.to_path_buf()];
    for library in &details.libraries {
        if !library_applies_to_current_os(library) {
            continue;
        }
        let Some(artifact) = library.downloads.as_ref().and_then(|downloads| downloads.artifact.as_ref()) else {
            continue;
        };
        let relative = artifact.path.as_deref().ok_or_else(|| {
            PlatformError::InvalidMetadata("Library artifact has no relative path".into())
        })?;
        let path = libraries_root.join(safe_relative_path(relative)?);
        if !file_matches(&path, artifact)? {
            return Err(PlatformError::Integrity(format!("Library is missing or failed verification: {relative}")));
        }
        entries.push(path);
    }
    std::env::join_paths(entries)
        .map_err(|error| PlatformError::InvalidMetadata(format!("Could not construct Java classpath: {error}")))
}

pub fn parse_java_major_version(version: &str) -> Option<u32> {
    let version = version.trim().trim_start_matches('"');
    let first = version.split(['.', '-', '+', '_']).next()?;
    let major = first.parse::<u32>().ok()?;
    if major == 1 {
        version.split('.').nth(1)?.parse().ok()
    } else {
        Some(major)
    }
}

/// Install common libraries and asset objects listed in Mojang's version JSON.
/// OS-filtered libraries are respected; native classifiers are intentionally
/// deferred until native extraction and launch support are implemented.
pub fn install_version_dependencies(
    details: &VersionDetails,
    game_root: &Path,
) -> Result<DependencyInstallSummary, PlatformError> {
    let mut summary = DependencyInstallSummary::default();

    for library in &details.libraries {
        if !library_applies_to_current_os(library) {
            continue;
        }
        let Some(artifact) = library.downloads.as_ref().and_then(|downloads| downloads.artifact.as_ref()) else {
            continue;
        };
        let relative = artifact.path.as_deref().ok_or_else(|| {
            PlatformError::InvalidMetadata("Library artifact has no relative path".into())
        })?;
        let relative_path = safe_relative_path(relative)?;
        let destination = game_root.join("libraries").join(relative_path);
        if destination.exists() {
            if file_matches(&destination, artifact)? {
                continue;
            }
            std::fs::remove_file(&destination)?;
        }
        let downloaded = download_verified_artifact(
            artifact,
            &destination,
            &["libraries.minecraft.net", "piston-data.mojang.com"],
        )?;
        summary.libraries_downloaded += 1;
        summary.bytes_downloaded = summary.bytes_downloaded.saturating_add(downloaded.size);
    }

    let os_key = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" };
    let arch_key = if cfg!(target_pointer_width = "64") { "64" } else { "32" };
    let natives_root = game_root.join("natives").join(&details.id);
    for library in &details.libraries {
        if !library_applies_to_current_os(library) {
            continue;
        }
        let Some(native_template) = library.natives.as_ref().and_then(|natives| natives.get(os_key)) else {
            continue;
        };
        let classifier = native_template.replace(concat!("$", "{arch}"), arch_key);
        let Some(artifact) = library.downloads.as_ref()
            .and_then(|downloads| downloads.classifiers.as_ref())
            .and_then(|classifiers| classifiers.get(&classifier)) else {
                continue;
            };
        let relative = artifact.path.as_deref().ok_or_else(|| {
            PlatformError::InvalidMetadata("Native library artifact has no relative path".into())
        })?;
        let archive_path = game_root.join("libraries").join(safe_relative_path(relative)?);
        if !archive_path.exists() || !file_matches(&archive_path, artifact)? {
            if archive_path.exists() { std::fs::remove_file(&archive_path)?; }
            let downloaded = download_verified_artifact(
                artifact,
                &archive_path,
                &["libraries.minecraft.net", "piston-data.mojang.com"],
            )?;
            summary.bytes_downloaded = summary.bytes_downloaded.saturating_add(downloaded.size);
            summary.native_libraries_downloaded += 1;
        }
        extract_native_archive(
            &archive_path,
            &natives_root,
            library.extract.as_ref(),
        )?;
    }

    if let Some(logging) = details.logging.as_ref().and_then(|metadata| metadata.client.as_ref()) {
        let relative_path = logging.file.path.as_deref().ok_or_else(|| {
            PlatformError::InvalidMetadata("Logging configuration is missing its relative path".into())
        })?;
        let destination = game_root.join("log_configs").join(safe_relative_path(relative_path)?);
        if !destination.exists() || !file_matches(&destination, &logging.file)? {
            if destination.exists() {
                std::fs::remove_file(&destination)?;
            }
            let downloaded = download_verified_artifact(
                &logging.file,
                &destination,
                &["piston-data.mojang.com", "launcher.mojang.com", "launchermeta.mojang.com"],
            )?;
            summary.bytes_downloaded = summary.bytes_downloaded.saturating_add(downloaded.size);
        }
        summary.logging_configuration = Some(destination);
    }

    if let Some(reference) = &details.asset_index {
        validate_sha1(&reference.sha1)?;
        if reference.size == 0 || reference.size > 64 * 1024 * 1024 {
            return Err(PlatformError::InvalidMetadata("Asset index size is outside the accepted limit".into()));
        }
        let index_dir = game_root.join("assets").join("indexes");
        std::fs::create_dir_all(&index_dir)?;
        let id = safe_component(&reference.id)?;
        let index_path = index_dir.join(format!("{id}.json"));
        let index_artifact = DownloadArtifact {
            sha1: reference.sha1.clone(),
            size: reference.size,
            url: reference.url.clone(),
            path: None,
        };
        validate_mojang_url(&index_artifact.url, &["piston-meta.mojang.com", "launchermeta.mojang.com"])?;
        if !index_path.exists() || !file_matches(&index_path, &index_artifact)? {
            if index_path.exists() {
                std::fs::remove_file(&index_path)?;
            }
            let downloaded = download_verified_artifact(
                &index_artifact,
                &index_path,
                &["piston-meta.mojang.com", "launchermeta.mojang.com"],
            )?;
            summary.bytes_downloaded = summary.bytes_downloaded.saturating_add(downloaded.size);
        }
        let index: AssetIndex = serde_json::from_slice(&std::fs::read(&index_path)?)
            .map_err(|error| PlatformError::InvalidMetadata(error.to_string()))?;
        if index.objects.len() > 2_000_000 {
            return Err(PlatformError::InvalidMetadata("Asset index contains too many objects".into()));
        }
        for object in index.objects.values() {
            validate_sha1(&object.hash)?;
            if object.size == 0 || object.size > 512 * 1024 * 1024 {
                return Err(PlatformError::InvalidMetadata("Asset object size is outside the accepted limit".into()));
            }
            let prefix = &object.hash[..2];
            let destination = game_root.join("assets").join("objects").join(prefix).join(&object.hash);
            let artifact = DownloadArtifact {
                sha1: object.hash.clone(),
                size: object.size,
                url: format!("https://resources.download.minecraft.net/{prefix}/{}", object.hash),
                path: None,
            };
            if destination.exists() && file_matches(&destination, &artifact)? {
                continue;
            }
            if destination.exists() {
                std::fs::remove_file(&destination)?;
            }
            let downloaded = download_verified_artifact(
                &artifact,
                &destination,
                &["resources.download.minecraft.net"],
            )?;
            summary.assets_downloaded += 1;
            summary.bytes_downloaded = summary.bytes_downloaded.saturating_add(downloaded.size);
        }
    }
    Ok(summary)
}


fn extract_native_archive(
    archive_path: &Path,
    destination: &Path,
    extraction: Option<&LibraryExtract>,
) -> Result<(), PlatformError> {
    use std::io::Write;
    std::fs::create_dir_all(destination)?;
    let file = std::fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|error| PlatformError::Archive(error.to_string()))?;
    let excludes = extraction.map(|config| config.exclude.as_slice()).unwrap_or(&[]);
    let mut extracted_bytes = 0_u64;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)
            .map_err(|error| PlatformError::Archive(error.to_string()))?;
        if entry.is_dir() { continue; }
        let Some(relative) = entry.enclosed_name().map(|path| path.to_path_buf()) else {
            return Err(PlatformError::InvalidMetadata("Native archive contains an unsafe path".into()));
        };
        if relative.components().any(|part| {
            part.as_os_str().to_string_lossy().starts_with("META-INF")
        }) || excludes.iter().any(|prefix| relative.to_string_lossy().starts_with(prefix)) {
            continue;
        }
        let size = entry.size();
        if size > 256 * 1024 * 1024 || extracted_bytes.saturating_add(size) > 1024 * 1024 * 1024 {
            return Err(PlatformError::InvalidMetadata("Native archive exceeds extraction limits".into()));
        }
        if entry.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000) {
            continue;
        }
        let output = destination.join(relative);
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::File::create(output)?;
        extracted_bytes = extracted_bytes.saturating_add(std::io::copy(&mut entry, &mut file)?);
        file.flush()?;
    }
    Ok(())
}

fn safe_component(value: &str) -> Result<&str, PlatformError> {
    if value.is_empty() || !value.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) {
        return Err(PlatformError::InvalidMetadata("Unsafe metadata path component".into()));
    }
    Ok(value)
}

fn safe_relative_path(value: &str) -> Result<PathBuf, PlatformError> {
    let path = Path::new(value);
    if path.as_os_str().is_empty() || path.is_absolute() || value.contains(char::from(92))
        || path.components().any(|part| !matches!(part, std::path::Component::Normal(_)))
    {
        return Err(PlatformError::InvalidMetadata("Unsafe library artifact path".into()));
    }
    Ok(path.to_path_buf())
}

fn hash_existing_download(
    path: &Path,
    artifact: &DownloadArtifact,
) -> Result<VerifiedDownload, PlatformError> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut sha1 = sha1::Sha1::new();
    let mut sha256 = sha2::Sha256::new();
    let mut size = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 { break; }
        size = size.saturating_add(count as u64);
        sha1.update(&buffer[..count]);
        sha256.update(&buffer[..count]);
    }
    let sha1 = format!("{:x}", sha1.finalize());
    if size != artifact.size || !sha1.eq_ignore_ascii_case(&artifact.sha1) {
        return Err(PlatformError::Integrity("Existing artifact failed verification".into()));
    }
    Ok(VerifiedDownload {
        path: path.to_path_buf(),
        size,
        sha1,
        sha256: format!("{:x}", sha256.finalize()),
    })
}

fn file_matches(path: &Path, artifact: &DownloadArtifact) -> Result<bool, PlatformError> {
    use std::io::Read;
    let metadata = std::fs::metadata(path)?;
    if metadata.len() != artifact.size {
        return Ok(false);
    }
    let mut file = std::fs::File::open(path)?;
    let mut digest = sha1::Sha1::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 { break; }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()).eq_ignore_ascii_case(&artifact.sha1))
}

fn library_applies_to_current_os(library: &LibraryEntry) -> bool {
    let Some(rules) = &library.rules else { return true; };
    let os_name = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" };
    let mut allowed = false;
    for rule in rules {
        let matches = rule.os.as_ref().and_then(|os| os.name.as_deref()).is_none_or(|name| name == os_name);
        if matches {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

fn metadata_http_client() -> Result<reqwest::blocking::Client, PlatformError> {
    Ok(reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("ElarumiClient/", env!("CARGO_PKG_VERSION")))
        .build()?)
}

fn validate_mojang_url(url: &str, allowed_hosts: &[&str]) -> Result<(), PlatformError> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|error| PlatformError::InvalidMetadata(error.to_string()))?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || !parsed.port_or_known_default().is_some_and(|port| port == 443)
        || !parsed.host_str().is_some_and(|host| allowed_hosts.contains(&host))
    {
        return Err(PlatformError::InvalidMetadata(
            "Metadata contains a URL outside the approved Mojang HTTPS hosts".into(),
        ));
    }
    Ok(())
}

fn validate_sha1(value: &str) -> Result<(), PlatformError> {
    if value.len() != 40 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(PlatformError::InvalidMetadata(
            "Metadata contains an invalid SHA-1 digest".into(),
        ));
    }
    Ok(())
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

/// Inspect a Java executable selected by the runtime manager.
pub fn inspect_java_executable(executable: PathBuf) -> Option<JavaInstallation> {
    inspect_java(executable)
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


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BedrockDataLocation {
    pub path: PathBuf,
    pub source: &'static str,
    pub official_store_install: bool,
}

/// Locates known Bedrock data directories without modifying or launching the game.
/// Windows Store package paths are treated as official; community launcher paths
/// on Linux are labelled explicitly and are not represented as Microsoft installs.
pub fn discover_bedrock_data_locations() -> Vec<BedrockDataLocation> {
    let mut candidates: Vec<(PathBuf, &'static str, bool)> = Vec::new();
    #[cfg(windows)]
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let packages = PathBuf::from(local).join("Packages");
        for package in ["Microsoft.MinecraftUWP_8wekyb3d8bbwe", "Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe"] {
            candidates.push((packages.join(package).join("LocalState").join("games").join("com.mojang"), "Microsoft Store package data", true));
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = env::var_os("HOME") {
        candidates.push((PathBuf::from(home).join("Library/Application Support/mcpelauncher/games/com.mojang"), "Community launcher data", false));
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = env::var_os("HOME") {
        let home = PathBuf::from(home);
        candidates.push((home.join(".local/share/mcpelauncher/games/com.mojang"), "Community launcher data", false));
        candidates.push((home.join(".var/app/io.mrarm.mcpelauncher/data/mcpelauncher/games/com.mojang"), "Flatpak community launcher data", false));
    }
    candidates.into_iter().filter_map(|(path, source, official_store_install)| {
        path.is_dir().then_some(BedrockDataLocation { path, source, official_store_install })
    }).collect()
}


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaServerStatus {
    pub version_name: String,
    pub protocol: i64,
    pub players_online: u64,
    pub players_max: u64,
    pub description: String,
}

/// One explicit Java status ping. No periodic scans or port sweeps.
pub fn query_java_server_status(host: &str, port: u16, timeout: Duration) -> Result<JavaServerStatus, PlatformError> {
    use std::io::{Read, Write};
    use std::net::ToSocketAddrs;
    if host.is_empty() || host.len() > 253 || host.chars().any(char::is_whitespace) || port == 0 {
        return Err(PlatformError::InvalidMetadata("Invalid server host or port".into()));
    }
    let address = (host, port).to_socket_addrs()?.next()
        .ok_or_else(|| PlatformError::InvalidMetadata("Server host did not resolve".into()))?;
    let mut stream = std::net::TcpStream::connect_timeout(&address, timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;

    let mut handshake = Vec::new();
    write_varint(&mut handshake, 0)?;
    write_varint(&mut handshake, 765)?;
    write_varint(&mut handshake, host.len() as i32)?;
    handshake.extend_from_slice(host.as_bytes());
    handshake.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut handshake, 1)?;
    let mut packet = Vec::new();
    write_varint(&mut packet, handshake.len() as i32)?;
    packet.extend_from_slice(&handshake);
    stream.write_all(&packet)?;
    stream.write_all(&[1, 0])?;

    let packet_length = read_varint(&mut stream)?;
    if !(1..=1_048_576).contains(&packet_length) {
        return Err(PlatformError::InvalidMetadata("Server status packet size is invalid".into()));
    }
    if read_varint(&mut stream)? != 0 {
        return Err(PlatformError::InvalidMetadata("Unexpected server status packet".into()));
    }
    let json_length = read_varint(&mut stream)?;
    if json_length < 2 || json_length > packet_length {
        return Err(PlatformError::InvalidMetadata("Server status JSON length is invalid".into()));
    }
    let mut bytes = vec![0_u8; json_length as usize];
    stream.read_exact(&mut bytes)?;
    let value: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| PlatformError::InvalidMetadata(error.to_string()))?;
    let version = value.get("version").ok_or_else(|| PlatformError::InvalidMetadata("Missing server version".into()))?;
    let players = value.get("players").ok_or_else(|| PlatformError::InvalidMetadata("Missing server player summary".into()))?;
    Ok(JavaServerStatus {
        version_name: version.get("name").and_then(serde_json::Value::as_str).unwrap_or("Unknown").to_owned(),
        protocol: version.get("protocol").and_then(serde_json::Value::as_i64).unwrap_or(-1),
        players_online: players.get("online").and_then(serde_json::Value::as_u64).unwrap_or(0),
        players_max: players.get("max").and_then(serde_json::Value::as_u64).unwrap_or(0),
        description: value.get("description").and_then(|v| v.get("text")).and_then(serde_json::Value::as_str)
            .or_else(|| value.get("description").and_then(serde_json::Value::as_str)).unwrap_or("").to_owned(),
    })
}

fn write_varint(output: &mut Vec<u8>, mut value: i32) -> Result<(), PlatformError> {
    loop {
        if value & !0x7f == 0 { output.push(value as u8); return Ok(()); }
        output.push(((value & 0x7f) | 0x80) as u8);
        value = ((value as u32) >> 7) as i32;
    }
}
fn read_varint(reader: &mut impl std::io::Read) -> Result<i32, PlatformError> {
    let mut result = 0_i32;
    for index in 0..5 {
        let mut byte = [0_u8; 1];
        reader.read_exact(&mut byte)?;
        result |= ((byte[0] & 0x7f) as i32) << (7 * index);
        if byte[0] & 0x80 == 0 { return Ok(result); }
    }
    Err(PlatformError::InvalidMetadata("Server sent an oversized VarInt".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_legacy_arguments_with_quoted_spaces() {
        assert_eq!(
            tokenize_legacy_arguments(r#"--username Player --gameDir "C:\Games\Minecraft Data" --demo"#).unwrap(),
            vec!["--username", "Player", "--gameDir", r"C:\Games\Minecraft Data", "--demo"]
        );
    }

    #[test]
    fn rejects_unclosed_legacy_argument_quotes() {
        assert!(tokenize_legacy_arguments(r#"--gameDir "unfinished"#).is_err());
    }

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
    fn rejects_non_mojang_download_hosts() {
        assert!(validate_mojang_url(
            "https://example.com/client.jar",
            &["piston-data.mojang.com"]
        )
        .is_err());
    }

    #[test]
    fn rejects_plain_http_download_urls() {
        assert!(validate_mojang_url(
            "http://piston-data.mojang.com/client.jar",
            &["piston-data.mojang.com"]
        )
        .is_err());
    }

    #[test]
    fn validates_sha1_shape() {
        assert!(validate_sha1("0123456789012345678901234567890123456789").is_ok());
        assert!(validate_sha1("not-a-hash").is_err());
    }

    #[test]
    fn parses_version_details_and_java_requirement() {
        let json = r#"{
            "id":"1.21.4",
            "type":"release",
            "releaseTime":"2024-12-03T00:00:00+00:00",
            "mainClass":"net.minecraft.client.main.Main",
            "javaVersion":{"component":"java-runtime-gamma","majorVersion":21},
            "downloads":{"client":{
                "sha1":"0123456789012345678901234567890123456789",
                "size":123456,
                "url":"https://piston-data.mojang.com/v1/objects/example/client.jar"
            }}
        }"#;
        let details: VersionDetails = serde_json::from_str(json).unwrap();
        assert_eq!(details.java_version.unwrap().major_version, 21);
        assert_eq!(details.downloads.client.size, 123456);
    }

    #[test]
    fn resolves_modern_argument_placeholders() {
        let entries = vec![ArgumentEntry::Plain("--username=${auth_player_name}".into())];
        let mut variables = LaunchVariables::default();
        variables.values.insert("auth_player_name".into(), "Elarumi".into());
        assert_eq!(
            resolve_argument_entries(&entries, &variables).unwrap(),
            vec!["--username=Elarumi"]
        );
    }

    #[test]
    fn skips_arguments_with_unmet_feature_rules() {
        let entries = vec![ArgumentEntry::Conditional(ConditionalArgument {
            rules: vec![ArgumentRule {
                action: "allow".into(),
                os: None,
                features: Some(HashMap::from([("is_demo_user".into(), true)])),
            }],
            value: ArgumentValue::One("--demo".into()),
        })];
        assert!(resolve_argument_entries(&entries, &LaunchVariables::default()).unwrap().is_empty());
    }

    #[test]
    fn parses_java_major_versions() {
        assert_eq!(parse_java_major_version("1.8.0_402"), Some(8));
        assert_eq!(parse_java_major_version("17.0.12"), Some(17));
        assert_eq!(parse_java_major_version("21.0.2"), Some(21));
        assert_eq!(parse_java_major_version("unknown"), None);
    }

    #[test]
    fn rejects_parent_traversal_library_paths() {
        assert!(safe_relative_path("../outside.jar").is_err());
        assert!(safe_relative_path("nested/../../outside.jar").is_err());
        assert!(safe_relative_path("org/example/library.jar").is_ok());
    }

    #[test]
    fn applies_library_os_rules() {
        let allowed = LibraryEntry {
            downloads: None,
            rules: Some(vec![LibraryRule {
                action: "allow".into(),
                os: Some(LibraryRuleOs { name: Some(if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" }.into()) }),
            }]),
            natives: None,
            extract: None,
        };
        let denied = LibraryEntry {
            downloads: None,
            rules: Some(vec![LibraryRule {
                action: "allow".into(),
                os: Some(LibraryRuleOs { name: Some("unsupported-os".into()) }),
            }]),
            natives: None,
            extract: None,
        };
        assert!(library_applies_to_current_os(&allowed));
        assert!(!library_applies_to_current_os(&denied));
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
