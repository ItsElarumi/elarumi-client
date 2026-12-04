mod state;
mod theme;
mod views;

use eframe::egui;
use state::{LauncherState, Page};
use std::time::Duration;

pub fn run() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Elarumi Client")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Elarumi Client",
        options,
        Box::new(|cc| Ok(Box::new(LauncherApp::new(cc)))),
    )
}

struct LauncherApp {
    state: LauncherState,
    game_process: Option<elarumi_runtime::GameProcess>,
}

impl LauncherApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        Self { state: LauncherState::new(), game_process: None }
    }

    fn poll_background_tasks(&mut self, ctx: &egui::Context) {
        if let Ok(result) = self.state.manifest_rx.try_recv() {
            self.state.manifest_loading = false;
            match result {
                Ok(manifest) => {
                    let release = manifest.latest.release.clone();
                    self.state.latest_release = manifest.versions.iter()
                        .find(|v| v.id == release).cloned();
                    self.state.latest_versions = Some((
                        manifest.latest.release,
                        manifest.latest.snapshot,
                        manifest.versions.len(),
                    ));
                    self.state.status = "Official version catalogue refreshed".into();
                }
                Err(error) => self.state.status = format!("Metadata request failed: {error}"),
            }
        }

        if let Ok(result) = self.state.java_scan_rx.try_recv() {
            self.state.java_scan_loading = false;
            match result {
                Ok(runtimes) => {
                    self.state.status = format!("Detected {} Java runtime(s)", runtimes.len());
                    self.state.java_installations = runtimes;
                }
                Err(error) => self.state.status = format!("Java runtime scan failed: {error}"),
            }
        }

        if let Ok(result) = self.state.launch_rx.try_recv() {
            self.state.launch_loading = false;
            match result {
                Ok(process) => {
                    self.state.status = format!("Minecraft launched · PID {}", process.id());
                    self.game_process = Some(process);
                }
                Err(error) => self.state.status = format!("Could not launch Minecraft: {error}"),
            }
        }

        if let Ok(result) = self.state.install_rx.try_recv() {
            self.state.install_loading = false;
            match result {
                Ok(installed) => {
                    self.state.status = format!("Minecraft {} verified and downloaded", installed.details.id);
                    self.state.install_result = Some(installed);
                }
                Err(error) => self.state.status = format!("Install failed: {error}"),
            }
        }

        while let Ok((id, result)) = self.state.server_ping_rx.try_recv() {
            self.state.server_pings_inflight = self.state.server_pings_inflight.saturating_sub(1);
            let message = match result {
                Ok(status) => format!("{} · {}/{} players · protocol {}", status.version_name, status.players_online, status.players_max, status.protocol),
                Err(error) => format!("Offline / unavailable: {error}"),
            };
            self.state.server_status_text.insert(id, message);
        }

        if let Ok(result) = self.state.auth_start_rx.try_recv() {
            self.state.auth_loading = false;
            match result {
                Ok(device) => {
                    self.state.status = "Microsoft device code ready · complete sign-in in your browser".into();
                    self.state.device_code = Some(device);
                }
                Err(error) => self.state.status = format!("Microsoft sign-in could not start: {error}"),
            }
        }
        if let Ok(result) = self.state.auth_finish_rx.try_recv() {
            self.state.auth_loading = false;
            self.state.device_code = None;
            match result {
                Ok(account) => {
                    let saved = elarumi_storage::StoredAccount {
                        provider: "microsoft".into(),
                        subject: account.identity.subject.clone(),
                        display_name: account.identity.display_name.clone(),
                        uuid: account.identity.uuid.clone(),
                        xuid: account.identity.xuid.clone(),
                        credential_id: account.credential.vault_id().to_owned(),
                    };
                    let persistence = elarumi_storage::save_account(&saved);
                    self.state.status = match persistence {
                        Ok(()) => format!("Signed in as {}", account.identity.display_name),
                        Err(error) => format!("Signed in, but account metadata could not be saved: {error}"),
                    };
                    self.state.auth_account = Some(account);
                }
                Err(error) => self.state.status = format!("Microsoft sign-in failed: {error}"),
            }
        }

        if let Ok(result) = self.state.mod_versions_rx.try_recv() {
            self.state.mod_versions_loading = false;
            match result {
                Ok(versions) => { self.state.mod_versions = versions; self.state.status = "Compatible mod versions loaded".into(); }
                Err(error) => self.state.status = format!("Could not load mod versions: {error}"),
            }
        }
        if let Ok(result) = self.state.mod_install_rx.try_recv() {
            self.state.mod_install_loading = false;
            match result {
                Ok(installed) => {
                    self.state.status = format!("Installed {} · SHA-256 {}", installed.manifest.name, installed.sha256);
                    self.state.installed_mods.push(installed);
                }
                Err(error) => self.state.status = format!("Mod installation failed: {error}"),
            }
        }

        if let Ok(result) = self.state.mod_search_rx.try_recv() {
            self.state.mod_search_loading = false;
            match result {
                Ok(projects) => { self.state.mod_search_results = projects; self.state.status = "Modrinth results refreshed".into(); }
                Err(error) => self.state.status = format!("Mod search failed: {error}"),
            }
        }

        if self.state.manifest_loading || self.state.install_loading || self.state.mod_search_loading || self.state.mod_versions_loading || self.state.mod_install_loading || self.state.auth_loading || self.state.java_scan_loading || self.state.launch_loading || self.state.server_pings_inflight > 0 {
            ctx.request_repaint_after(Duration::from_millis(180));
        }
    }

    fn dispatch_commands(&mut self) {
        if self.state.request_java_scan {
            self.state.request_java_scan = false;
            if !self.state.java_scan_loading {
                self.state.java_scan_loading = true;
                let sender = self.state.java_scan_tx.clone();
                let _ = std::thread::Builder::new().name("elarumi-java-discovery".into()).spawn(move || {
                    let result = Ok(elarumi_platform::discover_java_installations());
                    let _ = sender.send(result);
                });
            }
        }

        if self.state.request_launch {
            self.state.request_launch = false;
            if !self.state.launch_loading {
                if let Some(installed) = self.state.install_result.clone() {
                    let account = self.state.auth_account.as_ref()
                        .map(|a| (a.identity.clone(), a.credential.clone()));
                    let required = installed.details.java_version.as_ref().map(|v| v.major_version);
                    let java = self.state.java_installations.iter().find(|runtime| {
                        match required {
                            Some(major) => runtime.version.as_deref()
                                .and_then(elarumi_platform::parse_java_major_version) == Some(major),
                            None => runtime.version.is_some(),
                        }
                    }).cloned();
                    if let Some((identity, credential)) = account {
                        let already_running = self.game_process.as_mut()
                            .is_some_and(|process| process.try_wait().ok().flatten().is_none());
                        if already_running {
                            self.state.status = "Minecraft is already running".into();
                        } else {
                            self.state.launch_loading = true;
                            let sender = self.state.launch_tx.clone();
                            let client_id = self.state.microsoft_client_id.clone();
                            let instance_id = if self.state.selected_instance_id.is_empty() {
                                "default".into()
                            } else {
                                self.state.selected_instance_id.clone()
                            };
                            self.state.status = if java.is_some() {
                                "Preparing Minecraft launch…".into()
                            } else {
                                "Downloading and verifying the required Java runtime…".into()
                            };
                            let spawn = std::thread::Builder::new()
                                .name("elarumi-java-launch".into())
                                .spawn(move || {
                                    let result = launch_java_process(installed, java, identity, credential, client_id, instance_id)
                                        .map_err(|error| error.to_string());
                                    let _ = sender.send(result);
                                });
                            if let Err(error) = spawn {
                                self.state.launch_loading = false;
                                self.state.status = format!("Could not start launch worker: {error}");
                            }
                        }
                    } else {
                        self.state.status = "Sign in with Microsoft before launching".into();
                    }
                } else {
                    self.state.status = "Install a verified Java version before launching".into();
                }
            }
        }
        if self.state.request_auth_logout {
            self.state.request_auth_logout = false;
            if let Some(account) = self.state.auth_account.take() {
                let _ = elarumi_auth::remove_credentials(&account.credential);
                let _ = elarumi_storage::remove_account();
                self.state.status = "Signed out · local profile data retained".into();
            }
            self.state.device_code = None;
        }
        if self.state.request_auth_start {
            self.state.request_auth_start = false;
            if !self.state.auth_loading {
                self.state.auth_loading = true;
                let sender = self.state.auth_start_tx.clone();
                let config = elarumi_auth::AuthConfig { microsoft_client_id: self.state.microsoft_client_id.clone(), poll_timeout: Duration::from_secs(900) };
                let _ = std::thread::Builder::new().name("elarumi-microsoft-device-code".into()).spawn(move || {
                    let result = elarumi_auth::begin_device_code(&config).map_err(|error| error.to_string());
                    let _ = sender.send(result);
                });
            }
        }
        if self.state.request_auth_finish {
            self.state.request_auth_finish = false;
            if !self.state.auth_loading {
                if let Some(device) = self.state.device_code.clone() {
                    self.state.auth_loading = true;
                    let sender = self.state.auth_finish_tx.clone();
                    let config = elarumi_auth::AuthConfig { microsoft_client_id: self.state.microsoft_client_id.clone(), poll_timeout: Duration::from_secs(900) };
                    let _ = std::thread::Builder::new().name("elarumi-microsoft-token-exchange".into()).spawn(move || {
                        let result = elarumi_auth::complete_device_code(&config, &device).map_err(|error| error.to_string());
                        let _ = sender.send(result);
                    });
                }
            }
        }
        for (id, host, port) in std::mem::take(&mut self.state.server_ping_requests) {
            let sender = self.state.server_ping_tx.clone();
            self.state.server_pings_inflight += 1;
            if std::thread::Builder::new().name("elarumi-server-ping".into()).spawn(move || {
                let result = elarumi_platform::query_java_server_status(&host, port, std::time::Duration::from_secs(4))
                    .map_err(|error| error.to_string());
                let _ = sender.send((id, result));
            }).is_err() {
                self.state.server_pings_inflight = self.state.server_pings_inflight.saturating_sub(1);
                self.state.status = "Could not start server status check".into();
            }
        }
        if self.state.request_manifest {
            self.state.request_manifest = false;
            if !self.state.manifest_loading {
                self.state.manifest_loading = true;
                let sender = self.state.manifest_tx.clone();
                let _ = std::thread::Builder::new()
                    .name("elarumi-version-index".into())
                    .spawn(move || {
                        let result = elarumi_platform::fetch_java_version_manifest()
                            .map_err(|error| error.to_string());
                        let _ = sender.send(result);
                    });
            }
        }

        if self.state.request_install {
            self.state.request_install = false;
            if let Some(version) = self.state.latest_release.clone() {
                if !self.state.install_loading {
                    self.state.install_loading = true;
                    self.state.install_result = None;
                    let sender = self.state.install_tx.clone();
                    let _ = std::thread::Builder::new()
                        .name("elarumi-java-install".into())
                        .spawn(move || {
                            let result = elarumi_storage::data_dir()
                                .map_err(|error| error.to_string())
                                .and_then(|root| {
                                    elarumi_platform::download_official_client_version(
                                        &version,
                                        &root.join("downloads").join("java"),
                                    )
                                    .map_err(|error| error.to_string())
                                });
                            let _ = sender.send(result);
                        });
                }
            }
        }

        if let Some(project_id) = self.state.request_mod_versions.take() {
            if !self.state.mod_versions_loading {
                self.state.mod_versions_loading = true;
                self.state.mod_versions.clear();
                let sender = self.state.mod_versions_tx.clone();
                let game_version = self.state.mod_game_version.clone();
                let loader = self.state.mod_loader.clone();
                let _ = std::thread::Builder::new().name("elarumi-modrinth-versions".into()).spawn(move || {
                    let result = elarumi_mods::ModrinthClient::new("ElarumiClient/0.1.0 (https://github.com/ItsElarumi/elarumi-client)")
                        .and_then(|client| client.versions(&project_id, Some(&game_version), Some(&loader)))
                        .map_err(|error| error.to_string());
                    let _ = sender.send(result);
                });
            }
        }
        if let Some(version) = self.state.mod_install_request.take() {
            if !self.state.mod_install_loading {
                self.state.mod_install_loading = true;
                let sender = self.state.mod_install_tx.clone();
                let game_version = self.state.mod_game_version.clone();
                let loader = self.state.mod_loader.clone();
                let instance_id = if self.state.selected_instance_id.is_empty() { "default".into() } else { self.state.selected_instance_id.clone() };
                let _ = std::thread::Builder::new().name("elarumi-mod-install".into()).spawn(move || {
                    let result = elarumi_storage::data_dir()
                        .map_err(|error| error.to_string())
                        .and_then(|root| {
                            let mods_dir = root.join("instances").join(instance_id).join("mods");
                            elarumi_mods::ModrinthClient::new("ElarumiClient/0.1.0 (https://github.com/ItsElarumi/elarumi-client)")
                                .and_then(|client| client.install_java_mod(&version, &game_version, &loader, &mods_dir))
                                .map_err(|error| error.to_string())
                        });
                    let _ = sender.send(result);
                });
            }
        }

        if self.state.request_mod_search {
            self.state.request_mod_search = false;
            if !self.state.mod_search_loading {
                self.state.mod_search_loading = true;
                let sender = self.state.mod_search_tx.clone();
                let query = self.state.mod_search_query.clone();
                let _ = std::thread::Builder::new().name("elarumi-modrinth-search".into()).spawn(move || {
                    let result = elarumi_mods::ModrinthClient::new("ElarumiClient/0.1.0")
                        .and_then(|client| client.search(&query, "mod", None, None, 20))
                        .map(|response| response.hits)
                        .map_err(|error| error.to_string());
                    let _ = sender.send(result);
                });
            }
        }

    }

    fn create_profile(&mut self) {
        match elarumi_core::InstanceProfile::new(self.state.new_name.clone(), self.state.edition) {
            Ok(profile) => {
                if self.state.selected_instance_id.is_empty() && profile.edition == elarumi_core::Edition::Java {
                    self.state.selected_instance_id = profile.id.to_string();
                }
                self.state.profiles.push(profile);
                self.state.status = match elarumi_storage::save_profiles(&self.state.profiles) {
                    Ok(()) => "Profile created and saved locally".into(),
                    Err(e) => format!("Profile created, but save failed: {e}"),
                };
                self.state.new_name.clear();
                self.state.show_create = false;
            }
            Err(e) => self.state.status = e.to_string(),
        }
    }
}

fn launch_java_process(
    installed: elarumi_platform::VersionInstallResult,
    java: Option<elarumi_platform::JavaInstallation>,
    identity: elarumi_auth::AccountIdentity,
    credential: elarumi_auth::CredentialHandle,
    client_id: String,
    instance_id: String,
) -> anyhow::Result<elarumi_runtime::GameProcess> {
    let root = elarumi_storage::data_dir()?;
    let game_root = root.join("downloads").join("java");
    let working_directory = root.join("instances").join(instance_id);
    std::fs::create_dir_all(&working_directory)?;
    let java = match java {
        Some(java) => java,
        None => {
            let requirement = installed.details.java_version.as_ref()
                .ok_or_else(|| anyhow::anyhow!("Minecraft metadata did not specify a Java runtime component"))?;
            let runtime = elarumi_platform::install_java_runtime(
                &requirement.component,
                &root.join("runtimes"),
            )?;
            let java = elarumi_platform::inspect_java_executable(runtime.executable.clone())
                .ok_or_else(|| anyhow::anyhow!("Downloaded Java runtime failed its version check"))?;
            let actual_major = java.version.as_deref()
                .and_then(elarumi_platform::parse_java_major_version);
            if actual_major != Some(requirement.major_version) {
                anyhow::bail!(
                    "Downloaded Java runtime version mismatch: expected {}, got {:?}",
                    requirement.major_version,
                    actual_major
                );
            }
            java
        }
    };
    let auth_config = elarumi_auth::AuthConfig {
        microsoft_client_id: client_id.clone(),
        poll_timeout: Duration::from_secs(30),
    };
    let token = elarumi_auth::refresh_minecraft_token(&auth_config, &credential)?;
    let mut variables = elarumi_platform::LaunchVariables::default();
    let values = [
        ("auth_player_name", identity.display_name.clone()),
        ("auth_uuid", identity.uuid.clone()),
        ("auth_access_token", token.clone()),
        ("auth_session", format!("token:{token}:{}", identity.uuid)),
        ("user_type", "msa".into()),
        ("user_properties", "{}".into()),
        ("clientid", client_id),
        ("auth_xuid", identity.xuid.unwrap_or_default()),
        ("version_name", installed.details.id.clone()),
        ("version_type", installed.details.kind.clone()),
        ("game_directory", working_directory.to_string_lossy().into_owned()),
        ("assets_root", game_root.join("assets").to_string_lossy().into_owned()),
        ("assets_index_name", installed.details.assets.clone().unwrap_or_else(|| "legacy".into())),
        ("natives_directory", game_root.join("natives").join(&installed.details.id).to_string_lossy().into_owned()),
        ("library_directory", game_root.join("libraries").to_string_lossy().into_owned()),
        ("launcher_name", "Elarumi Client".into()),
        ("launcher_version", "0.1.0".into()),
        ("classpath_separator", if cfg!(windows) { ";".into() } else { ":".into() }),
        ("resolution_width", "1280".into()),
        ("resolution_height", "720".into()),
        ("demo", "false".into()),
        ("quickPlayPath", String::new()),
        ("quickPlaySingleplayer", String::new()),
        ("quickPlayMultiplayer", String::new()),
        ("quickPlayRealms", String::new()),
    ];
    for (key, value) in values {
        variables.values.insert(key.into(), value);
    }
    for feature in [
        "has_custom_resolution",
        "is_demo_user",
        "has_quick_plays_support",
        "is_quick_play_singleplayer",
        "is_quick_play_multiplayer",
        "is_quick_play_realms",
    ] {
        variables.features.insert(feature.into(), false);
    }
    if let Some(logging) = &installed.dependencies.logging_configuration {
        variables.values.insert("path".into(), logging.to_string_lossy().into_owned());
    }
    let plan = elarumi_platform::prepare_java_launch_plan(
        &installed.details,
        &java,
        &installed.download.path,
        &game_root,
        &working_directory,
        &variables,
    )?;
    Ok(elarumi_runtime::GameProcess::start(&elarumi_runtime::ProcessSpec {
        executable: plan.executable,
        arguments: plan.arguments,
        working_directory: plan.working_directory,
        environment: Vec::new(),
    })?)
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_tasks(ctx);
        views::sidebar(ctx, &mut self.state);

        egui::TopBottomPanel::top("elarumi_header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(self.state.page.title());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("RUST NATIVE · PREVIEW").small().color(theme::accent()));
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(14.0);
                match self.state.page {
                    Page::Home => views::home(ui, &mut self.state),
                    Page::Instances => views::instances(ui, &mut self.state),
                    Page::Servers => views::servers(ui, &mut self.state),
                    Page::Mods => views::mods(ui, &mut self.state),
                    Page::Settings => views::settings(ui, &mut self.state),
                }
            });
        });

        self.dispatch_commands();
        let process_exited = if let Some(process) = &mut self.game_process {
            match process.try_wait() {
                Ok(Some(status)) => { self.state.status = format!("Minecraft exited with {status}"); true },
                Err(error) => { self.state.status = format!("Could not read game process status: {error}"); true },
                Ok(None) => false,
            }
        } else { false };
        if process_exited { self.game_process = None; }
        if self.game_process.is_some() { ctx.request_repaint_after(Duration::from_millis(500)); }

        egui::TopBottomPanel::bottom("elarumi_status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&self.state.status).small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("BEYOND THE GAME").small().color(theme::accent()));
                });
            });
        });

        if self.state.show_create {
            let mut create = false;
            egui::Window::new("Create instance")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Instance name");
                    ui.text_edit_singleline(&mut self.state.new_name);
                    ui.label("Edition");
                    egui::ComboBox::from_id_salt("edition-picker")
                        .selected_text(self.state.edition.to_string())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.state.edition, elarumi_core::Edition::Java, "Java");
                            ui.selectable_value(&mut self.state.edition, elarumi_core::Edition::Bedrock, "Bedrock");
                        });
                    ui.add_space(8.0);
                    ui.label("This creates local organisation metadata only.");
                    if ui.add_enabled(!self.state.new_name.trim().is_empty(), egui::Button::new("Create instance")).clicked() {
                        create = true;
                    }
                    if ui.button("Cancel").clicked() { self.state.show_create = false; }
                });
            if create { self.create_profile(); }
        }
    }
}

