//! Edition-aware content catalogue, provider clients and path safety.
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind { JavaMod, ResourcePack, ShaderPack, BedrockAddon, BedrockResourcePack }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentManifest {
    pub id: String, pub name: String, pub version: String, pub kind: ContentKind,
    pub game_versions: Vec<String>, pub loader: Option<String>, pub sha256: String,
}
#[derive(Debug, Error)]
pub enum ContentError {
    #[error("Invalid content identifier")] InvalidId,
    #[error("Invalid SHA-256 digest")] InvalidHash,
    #[error("Unsafe destination path")] UnsafePath,
    #[error("Provider request failed: {0}")] Network(#[from] reqwest::Error),
    #[error("Provider returned an invalid response: {0}")] InvalidResponse(String),
    #[error("Downloaded file hash does not match provider metadata")] HashMismatch,
    #[error("I/O error: {0}")] Io(#[from] std::io::Error),
}
impl ContentManifest {
    pub fn validate(&self) -> Result<(), ContentError> {
        if self.id.is_empty() || self.id.len() > 128 || !self.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { return Err(ContentError::InvalidId); }
        if self.sha256.len() != 64 || !self.sha256.chars().all(|c| c.is_ascii_hexdigit()) { return Err(ContentError::InvalidHash); }
        Ok(())
    }
}
pub fn safe_content_destination(root: &Path, relative: &Path) -> Result<PathBuf, ContentError> {
    if relative.as_os_str().is_empty() { return Err(ContentError::UnsafePath); }
    for component in relative.components() {
        if !matches!(component, Component::Normal(_)) { return Err(ContentError::UnsafePath); }
    }
    Ok(root.join(relative))
}
#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthSearchResponse { pub hits: Vec<ModrinthProject>, pub offset: u32, pub limit: u32, pub total_hits: u32 }
#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthProject {
    pub project_id: String, pub slug: String, pub title: String, pub description: String,
    pub project_type: String, pub downloads: u64, pub follows: u64, pub categories: Vec<String>,
    pub versions: Vec<String>, pub icon_url: Option<String>, pub author: String,
    pub latest_version: Option<String>, pub license: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthVersion {
    pub id: String, pub project_id: String, pub name: String, pub version_number: String,
    pub game_versions: Vec<String>, pub loaders: Vec<String>, pub files: Vec<ModrinthFile>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthFile {
    pub hashes: ModrinthHashes, pub url: String, pub filename: String,
    pub primary: bool, pub size: u64,
}
#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthHashes { pub sha1: Option<String>, pub sha512: Option<String> }

pub struct ModrinthClient { http: Client }
impl ModrinthClient {
    pub fn new(user_agent: &str) -> Result<Self, ContentError> {
        let http = Client::builder().user_agent(user_agent).timeout(std::time::Duration::from_secs(30)).build()?;
        Ok(Self { http })
    }
    pub fn search(&self, query: &str, project_type: &str, game_version: Option<&str>, loader: Option<&str>, limit: u8) -> Result<ModrinthSearchResponse, ContentError> {
        let mut request = self.http.get("https://api.modrinth.com/v2/search")
            .query(&[("query", query), ("limit", &limit.clamp(1, 100).to_string())]);
        let mut facets = vec![vec![format!("project_type:{project_type}")]];
        if let Some(version) = game_version { facets.push(vec![format!("versions:{version}")]); }
        if let Some(loader) = loader { facets.push(vec![format!("categories:{loader}")]); }
        request = request.query(&[("facets", serde_json::to_string(&facets).map_err(|e| ContentError::InvalidResponse(e.to_string()))?)]);
        Ok(request.send()?.error_for_status()?.json()?)
    }
    pub fn versions(&self, project_id: &str, game_version: Option<&str>, loader: Option<&str>) -> Result<Vec<ModrinthVersion>, ContentError> {
        if project_id.is_empty() || !project_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return Err(ContentError::InvalidId); }
        let mut request = self.http.get(format!("https://api.modrinth.com/v2/project/{project_id}/version"));
        if let Some(version) = game_version {
            let encoded = serde_json::to_string(&[version]).map_err(|e| ContentError::InvalidResponse(e.to_string()))?;
            request = request.query(&[("game_versions", encoded)]);
        }
        if let Some(loader) = loader {
            let encoded = serde_json::to_string(&[loader]).map_err(|e| ContentError::InvalidResponse(e.to_string()))?;
            request = request.query(&[("loaders", encoded)]);
        }
        Ok(request.send()?.error_for_status()?.json()?)
    }
    /// Downloads one provider-listed file and verifies size and SHA-1 before storing.
    pub fn download_verified(&self, file: &ModrinthFile, destination: &Path) -> Result<String, ContentError> {
        if !file.url.starts_with("https://cdn.modrinth.com/") { return Err(ContentError::InvalidResponse("unexpected download host".into())); }
        let expected_sha1 = file.hashes.sha1.as_deref();
        let expected_sha512 = file.hashes.sha512.as_deref();
        if expected_sha1.is_none() && expected_sha512.is_none() {
            return Err(ContentError::InvalidResponse("provider supplied no supported checksum".into()));
        }
        let response = self.http.get(&file.url).send()?.error_for_status()?;
        let bytes = read_bounded(response, file.size)?; 
        if bytes.len() as u64 != file.size { return Err(ContentError::InvalidResponse("download size mismatch".into())); }
        if let Some(expected) = expected_sha1 {
            let actual = format!("{:x}", sha1::Sha1::digest(&bytes));
            if !actual.eq_ignore_ascii_case(expected) { return Err(ContentError::HashMismatch); }
        } else if let Some(expected) = expected_sha512 {
            let actual = format!("{:x}", sha2::Sha512::digest(&bytes));
            if !actual.eq_ignore_ascii_case(expected) { return Err(ContentError::HashMismatch); }
        }
        let digest = format!("{:x}", Sha256::digest(&bytes));
        if let Some(parent) = destination.parent() { std::fs::create_dir_all(parent)?; }
        let temporary = destination.with_extension("download.tmp");
        std::fs::write(&temporary, &bytes)?;
        #[cfg(windows)]
        if destination.exists() { std::fs::remove_file(destination)?; }
        std::fs::rename(temporary, destination)?;
        Ok(digest)
    }
}


/// CurseForge is supported only when the user supplies their own API key.
/// Keys are kept in memory by this client and are never written to logs.
pub struct CurseForgeClient { http: Client, api_key: String }
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeSearchResponse { pub data: Vec<CurseForgeMod>, pub pagination: CurseForgePagination }
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgePagination { pub index: u32, pub page_size: u32, pub result_count: u32, pub total_count: u32 }
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeMod {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub summary: String,
    pub download_count: f64,
    pub website_url: String,
    pub latest_files: Vec<CurseForgeFile>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeFile {
    pub id: u64,
    pub file_name: String,
    pub download_url: Option<String>,
    pub file_length: u64,
    pub game_versions: Vec<String>,
    pub hashes: Vec<CurseForgeHash>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeHash { pub value: String, pub algo: u32 }

impl CurseForgeClient {
    pub fn new(api_key: String, user_agent: &str) -> Result<Self, ContentError> {
        if api_key.trim().is_empty() { return Err(ContentError::InvalidResponse("CurseForge API key is required".into())); }
        let http = Client::builder().user_agent(user_agent).timeout(std::time::Duration::from_secs(30)).build()?;
        Ok(Self { http, api_key })
    }

    pub fn search_minecraft(&self, query: &str, game_version: Option<&str>, page_size: u8) -> Result<CurseForgeSearchResponse, ContentError> {
        let mut request = self.http.get("https://api.curseforge.com/v1/mods/search")
            .header("x-api-key", &self.api_key)
            .query(&[("gameId", "432"), ("searchFilter", query), ("pageSize", &page_size.clamp(1, 50).to_string())]);
        if let Some(version) = game_version { request = request.query(&[("gameVersion", version)]); }
        Ok(request.send()?.error_for_status()?.json()?)
    }

    pub fn download_file(&self, file: &CurseForgeFile, destination: &Path) -> Result<String, ContentError> {
        let url = file.download_url.as_deref().ok_or_else(|| ContentError::InvalidResponse("provider did not supply a downloadable file URL".into()))?;
        let parsed = reqwest::Url::parse(url).map_err(|e| ContentError::InvalidResponse(e.to_string()))?;
        let host = parsed.host_str().unwrap_or_default();
        if parsed.scheme() != "https" || !(host == "forgecdn.net" || host.ends_with(".forgecdn.net") || host == "curseforge.com" || host.ends_with(".curseforge.com")) {
            return Err(ContentError::InvalidResponse("download host is not an approved CurseForge CDN".into()));
        }
        // Never forward the API key to a CDN or arbitrary download host.
        let response = self.http.get(parsed).send()?.error_for_status()?;
        let bytes = read_bounded(response, file.file_length)?;
        if bytes.len() as u64 != file.file_length { return Err(ContentError::InvalidResponse("download size mismatch".into())); }
        let hash = file.hashes.iter().find(|h| h.algo == 1)
            .ok_or_else(|| ContentError::InvalidResponse("CurseForge file has no SHA-1 checksum".into()))?;
        let actual = format!("{:x}", sha1::Sha1::digest(&bytes));
        if !actual.eq_ignore_ascii_case(&hash.value) { return Err(ContentError::HashMismatch); }
        let digest = format!("{:x}", Sha256::digest(&bytes));
        if let Some(parent) = destination.parent() { std::fs::create_dir_all(parent)?; }
        let temporary = destination.with_extension("download.tmp");
        std::fs::write(&temporary, &bytes)?;
        std::fs::rename(temporary, destination)?;
        Ok(digest)
    }
}

fn read_bounded(response: reqwest::blocking::Response, expected_size: u64) -> Result<Vec<u8>, ContentError> {
    use std::io::Read;
    const MAX_CONTENT_BYTES: u64 = 536_870_912;
    if expected_size == 0 || expected_size > MAX_CONTENT_BYTES {
        return Err(ContentError::InvalidResponse("provider file exceeds the 512 MiB safety limit".into()));
    }
    if response.content_length().is_some_and(|length| length > MAX_CONTENT_BYTES) {
        return Err(ContentError::InvalidResponse("provider response exceeds the 512 MiB safety limit".into()));
    }
    let mut limited = response.take(MAX_CONTENT_BYTES + 1);
    let mut bytes = Vec::with_capacity(expected_size as usize);
    limited.read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_CONTENT_BYTES {
        return Err(ContentError::InvalidResponse("provider response exceeded the safety limit".into()));
    }
    Ok(bytes)
}


#[derive(Debug, Clone)]
pub struct InstalledContent {
    pub path: PathBuf,
    pub sha256: String,
    pub manifest: ContentManifest,
}

impl ModrinthClient {
    /// Installs a single compatible JAR into an instance's mods directory.
    /// The caller must explicitly invoke this after presenting the selected version.
    pub fn install_java_mod(
        &self,
        version: &ModrinthVersion,
        expected_game_version: &str,
        expected_loader: &str,
        mods_directory: &Path,
    ) -> Result<InstalledContent, ContentError> {
        if !version.game_versions.iter().any(|v| v == expected_game_version) ||
            !version.loaders.iter().any(|loader| loader.eq_ignore_ascii_case(expected_loader)) {
            return Err(ContentError::InvalidResponse("mod version is not compatible with the selected Minecraft version and loader".into()));
        }
        let file = version.files.iter().find(|file| file.primary)
            .or_else(|| version.files.first())
            .ok_or_else(|| ContentError::InvalidResponse("provider version contains no downloadable files".into()))?;
        let filename = Path::new(&file.filename);
        if filename.components().count() != 1 || filename.file_name().and_then(|n| n.to_str()) != Some(file.filename.as_str()) ||
            filename.extension().and_then(|e| e.to_str()) != Some("jar") {
            return Err(ContentError::UnsafePath);
        }
        let destination = safe_content_destination(mods_directory, filename)?;
        let sha256 = self.download_verified(file, &destination)?;
        let manifest = ContentManifest {
            id: version.project_id.clone(),
            name: version.name.clone(),
            version: version.version_number.clone(),
            kind: ContentKind::JavaMod,
            game_versions: version.game_versions.clone(),
            loader: Some(expected_loader.to_owned()),
            sha256: sha256.clone(),
        };
        manifest.validate()?;
        Ok(InstalledContent { path: destination, sha256, manifest })
    }
}
