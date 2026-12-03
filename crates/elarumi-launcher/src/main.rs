use eframe::egui;
use std::sync::mpsc::{self, Receiver, Sender};
use elarumi_core::{Edition, InstanceProfile};
use elarumi_platform::{
    discover_java_installations, download_official_client_version, fetch_java_version_manifest,
    GameVersion, JavaInstallation, VersionInstallResult, VersionManifest,
};
use tracing_subscriber::EnvFilter;

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Elarumi Client")
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Elarumi Client",
        options,
        Box::new(|cc| Ok(Box::new(LauncherApp::new(cc)))),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Instances,
    Servers,
    Mods,
    Settings,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Instances => "Instances",
            Self::Servers => "Servers",
            Self::Mods => "Mods",
            Self::Settings => "Settings",
        }
    }
}

struct LauncherApp {
    page: Page,
    profiles: Vec<InstanceProfile>,
    java_installations: Vec<JavaInstallation>,
    manifest_tx: Sender<Result<VersionManifest, String>>,
    manifest_rx: Receiver<Result<VersionManifest, String>>,
    manifest_loading: bool,
    latest_versions: Option<(String, String, usize)>,
    latest_release_entry: Option<GameVersion>,
    install_tx: Sender<Result<VersionInstallResult, String>>,
    install_rx: Receiver<Result<VersionInstallResult, String>>,
    install_loading: bool,
    install_result: Option<VersionInstallResult>,
    new_name: String,
    edition: Edition,
    show_create: bool,
    status: String,
}

impl LauncherApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        cc.egui_ctx.set_style(style);

        let profiles = elarumi_storage::load_profiles().unwrap_or_default();
        let java_installations = discover_java_installations();
        let (manifest_tx, manifest_rx) = mpsc::channel();
        let (install_tx, install_rx) = mpsc::channel();

        Self {
            page: Page::Overview,
            profiles,
            java_installations,
            manifest_tx,
            manifest_rx,
            manifest_loading: false,
            latest_versions: None,
            latest_release_entry: None,
            install_tx,
            install_rx,
            install_loading: false,
            install_result: None,
            new_name: String::new(),
            edition: Edition::Java,
            show_create: false,
            status: "Ready · Local-only mode".into(),
        }
    }

    fn accent() -> egui::Color32 {
        egui::Color32::from_rgb(174, 105, 255)
    }

    fn create_profile(&mut self) {
        match InstanceProfile::new(self.new_name.clone(), self.edition) {
            Ok(profile) => {
                self.profiles.push(profile);
                self.status = match elarumi_storage::save_profiles(&self.profiles) {
                    Ok(()) => "Profile created and saved locally".into(),
                    Err(error) => format!("Save failed: {error}"),
                };
                self.new_name.clear();
                self.show_create = false;
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(210.0)
            .show(ctx, |ui| {
                ui.add_space(18.0);
                ui.heading(egui::RichText::new("ELARUMI").color(Self::accent()).strong());
                ui.label("CLIENT · RUST EDITION");
                ui.add_space(28.0);

                for page in [
                    Page::Overview,
                    Page::Instances,
                    Page::Servers,
                    Page::Mods,
                    Page::Settings,
                ] {
                    if ui
                        .selectable_label(self.page == page, page.label())
                        .clicked()
                    {
                        self.page = page;
                    }
                }

                ui.with_layout(
                    egui::Layout::bottom_up(egui::Align::Min),
                    |ui| {
                        ui.label(
                            egui::RichText::new("BEYOND THE GAME")
                                .small()
                                .color(Self::accent()),
                        );
                    },
                );
            });
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Overview => {
                ui.heading("Beyond the Game.");
                ui.label("Your Minecraft hub, built in Rust.");
                ui.add_space(20.0);

                ui.horizontal(|ui| {
                    ui.group(|ui| {
                        ui.heading(self.profiles.len().to_string());
                        ui.label("Local profiles");
                    });
                    ui.group(|ui| {
                        ui.heading("Java + Bedrock");
                        ui.label("Edition boundaries");
                    });
                    ui.group(|ui| {
                        ui.heading("OFF");
                        ui.label("Telemetry");
                    });
                });

                ui.add_space(20.0);
                ui.heading("Getting started");
                ui.label("Create a local profile to organise your installations.");

                if ui.button("Create your first profile").clicked() {
                    self.page = Page::Instances;
                    self.show_create = true;
                }
            }
            Page::Instances => {
                ui.heading("Instances");
                ui.label("Manage your local Java and Bedrock profiles.");
                ui.add_space(12.0);

                if ui.button("+ Create profile").clicked() {
                    self.show_create = true;
                }

                for profile in &self.profiles {
                    ui.group(|ui| {
                        ui.strong(&profile.name);
                        ui.label(format!(
                            "{} · Created {}",
                            profile.edition,
                            profile.created_at.format("%Y-%m-%d")
                        ));
                    });
                }

                if self.profiles.is_empty() {
                    ui.label("No profiles yet.");
                }

                ui.add_space(20.0);
                ui.heading("Official Minecraft Java versions");
                ui.label("Fetches Mojang metadata and can install the official client JAR after checksum verification.");

                let check_versions = ui
                    .add_enabled(!self.manifest_loading, egui::Button::new("Check latest versions"))
                    .clicked();
                if check_versions {
                    self.manifest_loading = true;
                    let sender = self.manifest_tx.clone();
                    std::thread::spawn(move || {
                        let result = fetch_java_version_manifest().map_err(|error| error.to_string());
                        let _ = sender.send(result);
                    });
                }

                if self.manifest_loading {
                    ui.label("Contacting Mojang metadata service…");
                }
                if let Some((release, snapshot, count)) = &self.latest_versions {
                    ui.label(format!("Latest release: {release}"));
                    ui.label(format!("Latest snapshot: {snapshot}"));
                    ui.label(format!("{count} versions listed in the manifest."));
                }

                if let Some(version) = self.latest_release_entry.clone() {
                    let install_clicked = ui
                        .add_enabled(!self.install_loading, egui::Button::new("Download verified latest release"))
                        .clicked();
                    if install_clicked {
                        self.install_loading = true;
                        self.install_result = None;
                        let sender = self.install_tx.clone();
                        std::thread::spawn(move || {
                            let result = elarumi_storage::data_dir()
                                .map_err(|error| error.to_string())
                                .and_then(|root| {
                                    download_official_client_version(
                                        &version,
                                        &root.join("downloads").join("java"),
                                    )
                                    .map_err(|error| error.to_string())
                                });
                            let _ = sender.send(result);
                        });
                    }
                }

                if self.install_loading {
                    ui.label("Downloading and verifying the official client JAR…");
                }
                if let Some(result) = &self.install_result {
                    ui.label(format!(
                        "Installed {} · Java {} required",
                        result.details.id,
                        result.details.java_version.as_ref()
                            .map(|requirement| requirement.major_version.to_string())
                            .unwrap_or_else(|| "version not specified".into())
                    ));
                    ui.label(format!("SHA-256: {}", result.download.sha256));
                    ui.label(format!("Libraries: {} · Native sets: {} · Assets: {} · Dependency bytes: {}", result.dependencies.libraries_downloaded, result.dependencies.native_libraries_downloaded, result.dependencies.assets_downloaded, result.dependencies.bytes_downloaded));
                    ui.label(result.download.path.display().to_string());
                }

                ui.heading("Detected Java runtimes");
                ui.label("Read-only scan of JAVA_HOME, PATH and common install locations.");

                if ui.button("Refresh Java scan").clicked() {
                    self.java_installations = discover_java_installations();
                    self.status = format!("Java scan complete · {} runtime(s) found", self.java_installations.len());
                }

                if self.java_installations.is_empty() {
                    ui.label("No Java runtime was detected. Install a supported Java runtime to play Java Edition.");
                } else {
                    for runtime in &self.java_installations {
                        ui.group(|ui| {
                            ui.strong(
                                runtime.version.as_deref().unwrap_or("Java version unknown"),
                            );
                            ui.label(runtime.executable.display().to_string());
                        });
                    }
                }
            }
            Page::Servers => {
                ui.heading("Server manager");
                ui.label("Saved destinations and server groups will be managed here.");
                ui.label("Live status probes are not implemented in this foundation.");
            }
            Page::Mods => {
                ui.heading("Mod library");
                ui.label(
                    "Modrinth and CurseForge integrations are planned, subject to their API terms.",
                );
                ui.label("Future installs will verify provenance, SHA-256 and scan results.");
            }
            Page::Settings => {
                ui.heading("Settings");
                ui.label("Elarumi Client · Rust foundation 0.1.0");
                ui.label("Privacy: telemetry disabled; no account connected.");
                ui.label("Storage: local profiles in your OS application data directory.");
                ui.label("Open-source core; hosted services may be proprietary.");
            }
        }
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.manifest_loading || self.install_loading {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }

        if let Ok(result) = self.manifest_rx.try_recv() {
            self.manifest_loading = false;
            match result {
                Ok(manifest) => {
                    let release_id = manifest.latest.release.clone();
                    self.latest_release_entry = manifest
                        .versions
                        .iter()
                        .find(|version| version.id == release_id)
                        .cloned();
                    self.latest_versions = Some((
                        manifest.latest.release,
                        manifest.latest.snapshot,
                        manifest.versions.len(),
                    ));
                    self.status = "Official Minecraft version metadata refreshed".into();
                }
                Err(error) => {
                    self.status = format!("Version metadata request failed: {error}");
                }
            }
        }

        if let Ok(result) = self.install_rx.try_recv() {
            self.install_loading = false;
            match result {
                Ok(installed) => {
                    self.status = format!("Verified Minecraft {} client JAR installed", installed.details.id);
                    self.install_result = Some(installed);
                }
                Err(error) => {
                    self.status = format!("Client download failed: {error}");
                }
            }
        }

        self.sidebar(ctx);

        egui::TopBottomPanel::top("topbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(self.page.label());
                ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.label(
                            egui::RichText::new("0.1.0 · PREVIEW").color(Self::accent()),
                        );
                    },
                );
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(12.0);
            egui::ScrollArea::vertical().show(ui, |ui| self.content(ui));
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&self.status).small());
                ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.label(
                            egui::RichText::new("BEYOND THE GAME · RUST")
                                .small()
                                .color(Self::accent()),
                        );
                    },
                );
            });
        });

        if self.show_create {
            egui::Window::new("Create profile")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Profile name");
                    ui.text_edit_singleline(&mut self.new_name);
                    ui.label("Edition");

                    egui::ComboBox::from_id_salt("edition-picker")
                        .selected_text(self.edition.to_string())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.edition, Edition::Java, "Java");
                            ui.selectable_value(
                                &mut self.edition,
                                Edition::Bedrock,
                                "Bedrock",
                            );
                        });

                    ui.add_space(8.0);
                    ui.label(
                        "Creates local profile metadata only; it does not download or modify Minecraft.",
                    );

                    let create_clicked = ui
                        .add_enabled(
                            !self.new_name.trim().is_empty(),
                            egui::Button::new("Create profile"),
                        )
                        .clicked();

                    if create_clicked {
                        self.create_profile();
                    }

                    ui.add_space(4.0);

                    let cancel_clicked = ui.button("Cancel").clicked();
                    if cancel_clicked {
                        self.show_create = false;
                    }
                });
        }
    }
}
