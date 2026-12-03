use std::sync::mpsc::{self, Receiver, Sender};
use elarumi_mods::ModrinthProject;

use elarumi_core::{Edition, InstanceProfile, ServerProfile};
use elarumi_platform::{GameVersion, JavaInstallation, VersionInstallResult, VersionManifest};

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
    pub(super) new_server_name: String,
    pub(super) new_server_address: String,
    pub(super) new_server_port: String,
    pub(super) new_server_edition: Edition,
    pub(super) java_installations: Vec<JavaInstallation>,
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
    pub(super) request_java_scan: bool,
    pub(super) mod_search_query: String,
    pub(super) mod_search_tx: Sender<Result<Vec<ModrinthProject>, String>>,
    pub(super) mod_search_rx: Receiver<Result<Vec<ModrinthProject>, String>>,
    pub(super) mod_search_loading: bool,
    pub(super) mod_search_results: Vec<ModrinthProject>,
    pub(super) request_mod_search: bool,
    pub(super) status: String,
}

impl LauncherState {
    pub(super) fn new() -> Self {
        let (manifest_tx, manifest_rx) = mpsc::channel();
        let (install_tx, install_rx) = mpsc::channel();
        let (mod_search_tx, mod_search_rx) = mpsc::channel();
        Self {
            page: Page::Home,
            profiles: elarumi_storage::load_profiles().unwrap_or_default(),
            servers: elarumi_storage::load_servers().unwrap_or_default(),
            new_server_name: String::new(), new_server_address: String::new(),
            new_server_port: "25565".into(), new_server_edition: Edition::Java,
            java_installations: elarumi_platform::discover_java_installations(),
            manifest_tx, manifest_rx, manifest_loading: false,
            latest_versions: None, latest_release: None,
            install_tx, install_rx, install_loading: false, install_result: None,
            new_name: String::new(), edition: Edition::Java, show_create: false,
            request_manifest: false, request_install: false, request_java_scan: false,
            mod_search_query: String::new(), mod_search_tx, mod_search_rx,
            mod_search_loading: false, mod_search_results: Vec::new(), request_mod_search: false,
            status: "Ready · local-first mode".into(),
        }
    }
}
