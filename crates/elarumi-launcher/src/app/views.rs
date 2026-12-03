use eframe::egui;

use super::{state::{LauncherState, Page}, theme};

pub(super) fn sidebar(ctx: &egui::Context, state: &mut LauncherState) {
    egui::SidePanel::left("elarumi_navigation")
        .resizable(false)
        .exact_width(220.0)
        .show(ctx, |ui| {
            ui.add_space(18.0);
            ui.heading(egui::RichText::new("ELARUMI").color(theme::accent()).strong());
            ui.label(egui::RichText::new("MINECRAFT CLIENT").small());
            ui.add_space(28.0);
            for page in [Page::Home, Page::Instances, Page::Servers, Page::Mods, Page::Settings] {
                let label = match page {
                    Page::Home => "⌂   Overview",
                    Page::Instances => "▣   Instances",
                    Page::Servers => "◎   Servers",
                    Page::Mods => "◇   Mods & packs",
                    Page::Settings => "⚙   Settings",
                };
                if ui.selectable_label(state.page == page, label).clicked() {
                    state.page = page;
                }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui.label(egui::RichText::new("BEYOND THE GAME").small().color(theme::accent()));
                ui.label(egui::RichText::new("Open-source core").small().weak());
            });
        });
}

pub(super) fn home(ui: &mut egui::Ui, state: &mut LauncherState) {
    ui.heading(egui::RichText::new("Your Minecraft, your way.").size(30.0).strong());
    ui.label("One native hub for Java and Bedrock experiences.");
    ui.add_space(18.0);

    ui.horizontal_wrapped(|ui| {
        metric(ui, &state.profiles.len().to_string(), "Instances");
        metric(ui, "JAVA + BEDROCK", "Edition support");
        metric(ui, "OFF", "Telemetry");
    });

    ui.add_space(24.0);
    ui.group(|ui| {
        ui.heading("Quick start");
        ui.label("Create an instance to keep game versions, content and settings organised.");
        if ui.button("＋  Create an instance").clicked() {
            state.page = Page::Instances;
            state.show_create = true;
        }
    });

    ui.add_space(16.0);
    ui.group(|ui| {
        ui.heading("Java Edition");
        ui.label("Version metadata and verified official client downloads.");
        if ui.add_enabled(!state.manifest_loading, egui::Button::new("Check official versions")).clicked() {
            state.manifest_loading = true;
            let tx = state.manifest_tx.clone();
            std::thread::Builder::new().name("elarumi-version-index".into()).spawn(move || {
                let result = elarumi_platform::fetch_java_version_manifest().map_err(|e| e.to_string());
                let _ = tx.send(result);
            }).ok();
        }
        if state.manifest_loading { ui.label("Fetching Mojang version metadata…"); }
        if let Some((release, snapshot, count)) = &state.latest_versions {
            ui.label(format!("Latest release: {release}  ·  Snapshot: {snapshot}  ·  {count} versions"));
        }
        if let Some(version) = state.latest_release.clone() {
            if ui.add_enabled(!state.install_loading, egui::Button::new(format!("Download verified release {}", version.id))).clicked() {
                state.install_loading = true;
                state.install_result = None;
                let tx = state.install_tx.clone();
                std::thread::Builder::new().name("elarumi-java-install".into()).spawn(move || {
                    let result = elarumi_storage::data_dir().map_err(|e| e.to_string()).and_then(|root| {
                        elarumi_platform::download_official_client_version(&version, &root.join("downloads").join("java"))
                            .map_err(|e| e.to_string())
                    });
                    let _ = tx.send(result);
                }).ok();
            }
        }
        if state.install_loading { ui.label("Downloading and verifying game files…"); }
        if let Some(result) = &state.install_result {
            ui.label(format!("Verified Minecraft {}", result.details.id));
            ui.label(format!("Client SHA-256: {}", result.download.sha256));
        }
    });
}

fn metric(ui: &mut egui::Ui, value: &str, label: &str) {
    ui.group(|ui| {
        ui.heading(egui::RichText::new(value).color(theme::accent()));
        ui.label(label);
    });
}

pub(super) fn instances(ui: &mut egui::Ui, state: &mut LauncherState, _create: &mut dyn FnMut()) {
    ui.heading("Your instances");
    ui.label("Separate installations and configurations without changing your system Minecraft folders.");
    ui.add_space(10.0);
    if ui.button("＋  New instance").clicked() { state.show_create = true; }

    for profile in &state.profiles {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.heading(&profile.name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(profile.edition.to_string()).color(theme::accent()));
                });
            });
            ui.label(format!("Created {}", profile.created_at.format("%d %b %Y")));
        });
    }
    if state.profiles.is_empty() {
        ui.label("No instances yet. Create one to get started.");
    }

    ui.add_space(24.0);
    ui.heading("Java runtime detection");
    ui.label("Read-only scan of JAVA_HOME, PATH and common installation locations.");
    if ui.button("Refresh Java runtimes").clicked() {
        state.java_installations = elarumi_platform::discover_java_installations();
        state.status = format!("Detected {} Java runtime(s)", state.java_installations.len());
    }
    if state.java_installations.is_empty() {
        ui.label("No Java runtime detected. A supported runtime is required to play Java Edition.");
    } else {
        for runtime in &state.java_installations {
            ui.group(|ui| {
                ui.strong(runtime.version.as_deref().unwrap_or("Java version unknown"));
                ui.label(runtime.executable.display().to_string());
            });
        }
    }
}

pub(super) fn servers(ui: &mut egui::Ui) {
    ui.heading("Server library");
    ui.label("Keep favourite multiplayer destinations in one place.");
    ui.add_space(12.0);
    ui.group(|ui| {
        ui.heading("Coming next");
        ui.label("Saved server profiles, notes, player counts and optional latency checks.");
        ui.label("Network probes will be opt-in and will never run against arbitrary hosts without user action.");
    });
}

pub(super) fn mods(ui: &mut egui::Ui) {
    ui.heading("Mods, resource packs & add-ons");
    ui.label("A single library for Java mods and Bedrock content, with edition-aware compatibility.");
    ui.add_space(12.0);
    ui.group(|ui| {
        ui.heading("Planned integrations");
        ui.label("Modrinth · CurseForge · Fabric · Quilt · Forge · NeoForge");
        ui.label("Bedrock add-ons and resource packs");
        ui.label("Hash verification, safe archive paths and clear source attribution");
    });
    ui.label("Third-party downloads will follow each provider's API terms and user approval.");
}

pub(super) fn settings(ui: &mut egui::Ui, state: &LauncherState) {
    ui.heading("Preferences");
    ui.group(|ui| {
        ui.heading("Privacy");
        ui.label("Telemetry: disabled");
        ui.label("Account: not connected");
        ui.label("Profiles: stored locally");
    });
    ui.group(|ui| {
        ui.heading("System");
        ui.label("Native Rust UI · Windows · Linux · macOS");
        ui.label(format!("Detected Java runtimes: {}", state.java_installations.len()));
    });
    ui.group(|ui| {
        ui.heading("Project");
        ui.label("Open-source core with optional proprietary Elarumi services.");
        ui.label("Minecraft game binaries remain official Microsoft/Mojang software.");
    });
}
