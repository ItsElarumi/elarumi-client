use std::{collections::HashMap, sync::mpsc::{self, Receiver, Sender}};
use elarumi_mods::{InstalledContent, ModrinthProject, ModrinthVersion};
use elarumi_auth::{AccountIdentity, AuthenticatedAccount, CredentialHandle, DeviceCode, IdentityProvider};

use elarumi_core::{Edition, InstanceProfile, ServerProfile};
use elarumi_platform::{BedrockDataLocation, GameVersion, JavaInstallation, JavaServerStatus, VersionInstallResult, VersionManifest};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Page { Home, Instances, Servers, Mods, Settings }

impl Page {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Home => "Overview",
            Self::Instances => "Instances",
            Self::Servers => "Servers",
            Self::Mods => "Mod library",
            Self::Settings => "Settings",
        }
    }
}

pub(super) struct LauncherState {
    pub(super) page: Page,
    pub(super) profiles: Vec<InstanceProfile>,
    pub(super) servers: Vec<ServerProfile>,
    pub(super) selected_instance_id: String,
    pub(super) new_server_name: String,
    pub(super) new_server_address: String,
    pub(super) new_server_port: String,
    pub(super) new_server_edition: Edition,
    pub(super) java_installations: Vec<JavaInstallation>,
    pub(super) java_scan_tx: Sender<Result<Vec<JavaInstallation>, String>>,
    pub(super) java_scan_rx: Receiver<Result<Vec<JavaInstallation>, String>>,
    pub(super) java_scan_loading: bool,
    pub(super) bedrock_locations: Vec<BedrockDataLocation>,
    pub(super) server_ping_tx: Sender<(String, Result<JavaServerStatus, String>)>,
    pub(super) server_ping_rx: Receiver<(String, Result<JavaServerStatus, String>)>,
    pub(super) server_ping_requests: Vec<(String, String, u16)>,
    pub(super) server_pings_inflight: usize,
    pub(super) server_status_text: HashMap<String, String>,
    pub(super) manifest_tx: Sender<Result<VersionManifest, String>>,
    pub(super) manifest_rx: Receiver<Result<VersionManifest, String>>,
    pub(super) manifest_loading: bool,
    pub(super) latest_versions: Option<(String, String, usize)>,
    pub(super) latest_release: Option<GameVersion>,
    pub(super) install_tx: Sender<Result<VersionInstallResult, String>>,
    pub(super) install_rx: Receiver<Result<VersionInstallResult, String>>,
    pub(super) install_loading: bool,
    pub(super) install_result: Option<VersionInstallResult>,
    pub(super) new_name: String,
    pub(super) edition: Edition,
    pub(super) show_create: bool,
    pub(super) request_manifest: bool,
    pub(super) request_install: bool,
    pub(super) request_launch: bool,
    pub(super) launch_tx: Sender<Result<elarumi_runtime::GameProcess, String>>,
    pub(super) launch_rx: Receiver<Result<elarumi_runtime::GameProcess, String>>,
    pub(super) launch_loading: bool,
    pub(super) request_java_scan: bool,
    pub(super) mod_search_query: String,
    pub(super) mod_search_tx: Sender<Result<Vec<ModrinthProject>, String>>,
    pub(super) mod_search_rx: Receiver<Result<Vec<ModrinthProject>, String>>,
    pub(super) mod_search_loading: bool,
    pub(super) mod_search_results: Vec<ModrinthProject>,
    pub(super) request_mod_search: bool,
    pub(super) mod_game_version: String,
    pub(super) mod_loader: String,
    pub(super) mod_version_project: Option<(String, String)>,
    pub(super) mod_versions_tx: Sender<Result<Vec<ModrinthVersion>, String>>,
    pub(super) mod_versions_rx: Receiver<Result<Vec<ModrinthVersion>, String>>,
    pub(super) mod_versions: Vec<ModrinthVersion>,
    pub(super) mod_versions_loading: bool,
    pub(super) request_mod_versions: Option<String>,
    pub(super) mod_install_tx: Sender<Result<InstalledContent, String>>,
    pub(super) mod_install_rx: Receiver<Result<InstalledContent, String>>,
    pub(super) mod_install_request: Option<ModrinthVersion>,
    pub(super) mod_install_loading: bool,
    pub(super) installed_mods: Vec<InstalledContent>,
    pub(super) microsoft_client_id: String,
    pub(super) auth_start_tx: Sender<Result<DeviceCode, String>>,
    pub(super) auth_start_rx: Receiver<Result<DeviceCode, String>>,
    pub(super) auth_finish_tx: Sender<Result<AuthenticatedAccount, String>>,
    pub(super) auth_finish_rx: Receiver<Result<AuthenticatedAccount, String>>,
    pub(super) device_code: Option<DeviceCode>,
    pub(super) auth_account: Option<AuthenticatedAccount>,
    pub(super) auth_loading: bool,
    pub(super) request_auth_start: bool,
    pub(super) request_auth_finish: bool,
    pub(super) request_auth_logout: bool,
    pub(super) status: String,
}

impl LauncherState {
    pub(super) fn new() -> Self {
        let (manifest_tx, manifest_rx) = mpsc::channel();
        let (install_tx, install_rx) = mpsc::channel();
        let (mod_search_tx, mod_search_rx) = mpsc::channel();
        let (mod_versions_tx, mod_versions_rx) = mpsc::channel();
        let (mod_install_tx, mod_install_rx) = mpsc::channel();
        let (server_ping_tx, server_ping_rx) = mpsc::channel();
        let (java_scan_tx, java_scan_rx) = mpsc::channel();
        let (launch_tx, launch_rx) = mpsc::channel();
        let (auth_start_tx, auth_start_rx) = mpsc::channel();
        let (auth_finish_tx, auth_finish_rx) = mpsc::channel();
        let profiles = elarumi_storage::load_profiles().unwrap_or_default();
        let selected_instance_id = profiles.iter().find(|profile| profile.edition == Edition::Java)
            .map(|profile| profile.id.to_string()).unwrap_or_default();
        let auth_account = elarumi_storage::load_account().ok().flatten().and_then(|saved| {
            if saved.provider != "microsoft" { return None; }
            Some(AuthenticatedAccount {
                identity: AccountIdentity { provider: IdentityProvider::Microsoft, subject: saved.subject, display_name: saved.display_name, uuid: saved.uuid, xuid: saved.xuid },
                credential: CredentialHandle::from_vault_id(saved.credential_id).ok()?,
            })
        });
        Self {
            page: Page::Home,
            profiles, selected_instance_id,
            servers: elarumi_storage::load_servers().unwrap_or_default(),
            new_server_name: String::new(), new_server_address: String::new(),
            new_server_port: "25565".into(), new_server_edition: Edition::Java,
            java_installations: Vec::new(), java_scan_tx, java_scan_rx, java_scan_loading: false,
            bedrock_locations: elarumi_platform::discover_bedrock_data_locations(),
            server_ping_tx, server_ping_rx, server_ping_requests: Vec::new(), server_pings_inflight: 0, server_status_text: HashMap::new(),
            manifest_tx, manifest_rx, manifest_loading: false,
            latest_versions: None, latest_release: None,
            install_tx, install_rx, install_loading: false, install_result: None,
            new_name: String::new(), edition: Edition::Java, show_create: false,
            request_manifest: false, request_install: false, request_launch: false, request_java_scan: true,
            mod_search_query: String::new(), mod_search_tx, mod_search_rx,
            mod_search_loading: false, mod_search_results: Vec::new(), request_mod_search: false,
            mod_game_version: String::new(), mod_loader: "fabric".into(), mod_version_project: None,
            mod_versions_tx, mod_versions_rx, mod_versions: Vec::new(), mod_versions_loading: false, request_mod_versions: None,
            mod_install_tx, mod_install_rx, mod_install_request: None, mod_install_loading: false, installed_mods: Vec::new(),
            microsoft_client_id: std::env::var("ELARUMI_MICROSOFT_CLIENT_ID").unwrap_or_default(),
            auth_start_tx, auth_start_rx, auth_finish_tx, auth_finish_rx,
            device_code: None, auth_account, auth_loading: false,
            request_auth_start: false, request_auth_finish: false, request_auth_logout: false,
            launch_tx, launch_rx, launch_loading: false,
            status: "Ready · local-first mode".into(),
        }
    }
}
