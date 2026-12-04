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
            state.request_manifest = true;
        }
        if state.manifest_loading { ui.label("Fetching Mojang version metadata…"); }
        if let Some((release, snapshot, count)) = &state.latest_versions {
            ui.label(format!("Latest release: {release}  ·  Snapshot: {snapshot}  ·  {count} versions"));
        }
        if let Some(version) = state.latest_release.clone() {
            if ui.add_enabled(!state.install_loading, egui::Button::new(format!("Download verified release {}", version.id))).clicked() {
                state.request_install = true;
            }
        }
        if state.install_loading { ui.label("Downloading and verifying game files…"); }
        if let Some(result) = &state.install_result {
            ui.label(format!("Verified Minecraft {}", result.details.id));
            ui.label(format!("Client SHA-256: {}", result.download.sha256));
            if state.auth_account.is_some() && !state.java_installations.is_empty() {
                if ui.add_enabled(!state.launch_loading, egui::Button::new(format!("Launch Minecraft {}", result.details.id))).clicked() {
                    state.request_launch = true;
                }
            } else {
                ui.label("Sign in with Microsoft and install a compatible Java runtime to enable launching.");
            }
        }
    });
}

fn metric(ui: &mut egui::Ui, value: &str, label: &str) {
    ui.group(|ui| {
        ui.heading(egui::RichText::new(value).color(theme::accent()));
        ui.label(label);
    });
}

pub(super) fn instances(ui: &mut egui::Ui, state: &mut LauncherState) {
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
        state.request_java_scan = true;
    }
    if state.java_scan_loading {
        ui.label("Scanning for Java runtimes…");
    } else if state.java_installations.is_empty() {
        ui.label("No Java runtime detected. Install a supported Java runtime, then refresh.");
    } else {
        for runtime in &state.java_installations {
            ui.group(|ui| {
                ui.strong(runtime.version.as_deref().unwrap_or("Java version unknown"));
                ui.label(runtime.executable.display().to_string());
            });
        }
    }
}

pub(super) fn servers(ui: &mut egui::Ui, state: &mut LauncherState) {
    ui.heading("Server library");
    ui.label("Save Java and Bedrock destinations locally. No server is contacted until you explicitly request a check.");
    ui.add_space(12.0);
    ui.group(|ui| {
        ui.heading("Add a server");
        ui.horizontal_wrapped(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut state.new_server_name);
            ui.label("Address");
            ui.text_edit_singleline(&mut state.new_server_address);
        });
        ui.horizontal(|ui| {
            ui.label("Port");
            ui.add(egui::TextEdit::singleline(&mut state.new_server_port).desired_width(80.0));
            egui::ComboBox::from_id_salt("server-edition")
                .selected_text(state.new_server_edition.to_string())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.new_server_edition, elarumi_core::Edition::Java, "Java");
                    ui.selectable_value(&mut state.new_server_edition, elarumi_core::Edition::Bedrock, "Bedrock");
                });
            let valid_port = state.new_server_port.parse::<u16>().is_ok_and(|p| p > 0);
            if ui.add_enabled(!state.new_server_name.trim().is_empty() && !state.new_server_address.trim().is_empty() && valid_port, egui::Button::new("Save server")).clicked() {
                match elarumi_core::ServerProfile::new(
                    state.new_server_name.clone(),
                    state.new_server_address.clone(),
                    state.new_server_port.parse().unwrap_or(25565),
                    state.new_server_edition,
                ) {
                    Ok(server) => {
                        state.servers.push(server);
                        state.status = match elarumi_storage::save_servers(&state.servers) {
                            Ok(()) => "Server saved locally".into(),
                            Err(error) => format!("Server added, but saving failed: {error}"),
                        };
                        state.new_server_name.clear();
                        state.new_server_address.clear();
                    }
                    Err(error) => state.status = error.to_string(),
                }
            }
        });
    });

    ui.add_space(12.0);
    ui.heading(format!("Saved servers ({})", state.servers.len()));
    let mut remove_id = None;
    let mut ping_server = None;
    for server in &state.servers {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.strong(&server.name);
                ui.label(egui::RichText::new(server.edition.to_string()).color(theme::accent()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Remove").clicked() { remove_id = Some(server.id); }
                });
            });
            ui.label(format!("{}:{}", server.address, server.port));
            if server.edition == elarumi_core::Edition::Java && ui.small_button("Check status").clicked() {
                ping_server = Some((server.id.to_string(), server.address.clone(), server.port));
            }
            if let Some(status) = state.server_status_text.get(&server.id.to_string()) { ui.label(status); }
            if let Some(notes) = &server.notes { ui.label(notes); }
        });
    }
    if let Some(request) = ping_server { state.server_ping_requests.push(request); }
    if let Some(id) = remove_id {
        state.servers.retain(|server| server.id != id);
        state.status = match elarumi_storage::save_servers(&state.servers) {
            Ok(()) => "Server removed".into(),
            Err(error) => format!("Server removed in memory, but saving failed: {error}"),
        };
    }
    if state.servers.is_empty() {
        ui.label("No saved servers yet.");
    }
}

pub(super) fn mods(ui: &mut egui::Ui, state: &mut LauncherState) {
    ui.heading("Mods, resource packs & add-ons");
    ui.label("Find Java mods on Modrinth, filter compatible releases and install verified JAR files into an Elarumi instance.");
    ui.add_space(10.0);
    let selected_name = state.profiles.iter().find(|profile| profile.id.to_string() == state.selected_instance_id)
        .map(|profile| profile.name.as_str()).unwrap_or("No Java instance selected");
    ui.horizontal(|ui| {
        ui.label("Target instance");
        egui::ComboBox::from_id_salt("mods-target-instance")
            .selected_text(selected_name)
            .show_ui(ui, |ui| {
                for profile in state.profiles.iter().filter(|profile| profile.edition == elarumi_core::Edition::Java) {
                    ui.selectable_value(&mut state.selected_instance_id, profile.id.to_string(), &profile.name);
                }
            });
    });
    if state.selected_instance_id.is_empty() {
        ui.label("Create a Java instance before installing mods.");
    }
    ui.horizontal(|ui| {
        ui.label("Minecraft version");
        ui.text_edit_singleline(&mut state.mod_game_version);
        ui.label("Loader");
        egui::ComboBox::from_id_salt("mod-loader")
            .selected_text(&state.mod_loader)
            .show_ui(ui, |ui| {
                for loader in ["fabric", "quilt", "forge", "neoforge"] {
                    ui.selectable_value(&mut state.mod_loader, loader.into(), loader);
                }
            });
    });
    ui.horizontal(|ui| {
        ui.text_edit_singleline(&mut state.mod_search_query);
        if ui.add_enabled(!state.mod_search_loading && !state.mod_search_query.trim().is_empty(), egui::Button::new("Search Modrinth")).clicked() {
            state.request_mod_search = true;
        }
    });
    if state.mod_search_loading { ui.label("Searching Modrinth…"); }
    let mut requested_project = None;
    for project in &state.mod_search_results {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.strong(&project.title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("{} downloads", project.downloads)).small().weak());
                });
            });
            ui.label(&project.description);
            ui.label(format!("Author: {} · Slug: {}", project.author, project.slug));
            ui.hyperlink_to("View on Modrinth", format!("https://modrinth.com/mod/{}", project.slug));
            if ui.add_enabled(!state.mod_versions_loading && !state.mod_game_version.trim().is_empty(), egui::Button::new("Show compatible releases")).clicked() {
                requested_project = Some((project.project_id.clone(), project.title.clone()));
            }
        });
    }
    if let Some((id, title)) = requested_project {
        state.mod_version_project = Some((id.clone(), title));
        state.request_mod_versions = Some(id);
    }

    if let Some((_, title)) = &state.mod_version_project {
        ui.add_space(12.0);
        ui.heading(format!("Releases · {title}"));
        if state.mod_versions_loading { ui.label("Checking game and loader compatibility…"); }
        let mut install_request = None;
        for version in &state.mod_versions {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(&version.version_number);
                    ui.label(egui::RichText::new(&version.name).small().weak());
                });
                ui.label(format!("Game versions: {} · Loaders: {}", version.game_versions.join(", "), version.loaders.join(", ")));
                if ui.add_enabled(!state.mod_install_loading && !state.selected_instance_id.is_empty(), egui::Button::new("Install verified JAR")).clicked() {
                    install_request = Some(version.clone());
                }
            });
        }
        if let Some(version) = install_request { state.mod_install_request = Some(version); }
        if state.mod_versions.is_empty() && !state.mod_versions_loading {
            ui.label("No compatible releases found for this game version and loader.");
        }
    }

    ui.add_space(16.0);
    ui.heading(format!("Installed mods ({})", state.installed_mods.len()));
    for installed in &state.installed_mods {
        ui.label(format!("{} {} · SHA-256 {} · {}", installed.manifest.name, installed.manifest.version, installed.sha256, installed.path.display()));
    }
    if state.mod_install_loading { ui.label("Downloading, verifying and installing selected mod…"); }
    ui.add_space(18.0);
    ui.group(|ui| {
        ui.heading("Other integrations");
        ui.label("CurseForge search/download client is available when you supply your own API key.");
        ui.label("Bedrock add-on archive installation and automatic mod-loader provisioning remain separate work.");
    });
}

pub(super) fn settings(ui: &mut egui::Ui, state: &mut LauncherState) {
    ui.heading("Preferences");
    ui.group(|ui| {
        ui.heading("Microsoft account");
        ui.label("Microsoft Entra public-client application ID");
        ui.text_edit_singleline(&mut state.microsoft_client_id);
        if let Some(account) = &state.auth_account {
            ui.label(format!("Signed in as {}", account.identity.display_name));
            ui.label(format!("Xbox/Minecraft profile ID: {}", account.identity.uuid));
            if ui.button("Sign out and remove saved credentials").clicked() {
                state.request_auth_logout = true;
            }
        } else {
            ui.label("Sign in through Microsoft's official device-code page. Elarumi Client never asks for your Microsoft password.");
            if ui.add_enabled(!state.auth_loading && !state.microsoft_client_id.trim().is_empty(), egui::Button::new("Start Microsoft sign-in")).clicked() {
                state.request_auth_start = true;
            }
            if let Some(device) = &state.device_code {
                ui.separator();
                ui.label(&device.message);
                ui.strong(egui::RichText::new(&device.user_code).size(26.0).color(theme::accent()));
                ui.hyperlink_to("Open Microsoft's verification page", &device.verification_uri);
                if ui.add_enabled(!state.auth_loading, egui::Button::new("I've completed sign-in · verify account")).clicked() {
                    state.request_auth_finish = true;
                }
            }
            if state.auth_loading { ui.label("Waiting for Microsoft authentication…"); }
        }
    });
    ui.group(|ui| {
        ui.heading("Privacy");
        ui.label("Telemetry: disabled");
        ui.label("Account: not connected");
        ui.label("Profiles: stored locally");
    });
    ui.group(|ui| {
        ui.heading("System");
        ui.label("Native Rust UI · Windows · Linux · macOS");
        ui.label(format!("Detected local Java runtimes: {}", state.java_installations.len()));
        ui.label("Missing compatible Java versions are downloaded from Mojang and verified automatically when you launch.");
        ui.label(format!("Detected Bedrock data locations: {}", state.bedrock_locations.len()));
        for location in &state.bedrock_locations {
            ui.label(format!("{} · {} · {}", location.source, if location.official_store_install { "Microsoft Store" } else { "community data" }, location.path.display()));
        }
    });
    ui.group(|ui| {
        ui.heading("Project");
        ui.label("Open-source core with optional proprietary Elarumi services.");
        ui.label("Minecraft game binaries remain official Microsoft/Mojang software.");
    });
}
