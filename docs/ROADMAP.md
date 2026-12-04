# Roadmap

Status reflects code present in the repository, not an assertion that all platforms have passed CI.

## 0.1 — Native Rust foundation
- [x] Rust workspace and crate boundaries.
- [x] Native egui desktop shell for Windows, Linux and macOS.
- [x] Separate application state, theme and Overview/Instances/Servers/Mods/Settings views.
- [x] Local instance and server profile persistence.
- [x] Local metadata export/import helpers and backups.
- [ ] Benchmark startup, idle memory and UI frame time on all target systems.

## 0.2 — Java Edition installation and launch
- [x] Discover installed Java runtimes.
- [x] Fetch official Mojang version manifest and version metadata.
- [x] Verify client JAR, libraries, asset index/objects, natives and logging configuration.
- [x] Resolve modern and legacy launch arguments.
- [x] Build Java classpath and enforce the required Java major version.
- [x] Wire launch planning to a direct Rust process supervisor.
- [x] Capture child stdout/stderr without blocking the process.
- [x] Select and provision compatible Java runtimes from official Mojang runtime metadata with SHA-1 verification, bounded downloads and safe staging.
- [x] Automatically install the required runtime in the background when no compatible local Java is available.
- [ ] Complete runtime validation and successful playable smoke tests on Windows/Linux/macOS.
- [ ] Instance import, cloning and restore workflows in the UI.

## 0.3 — Identity and account
- [x] Microsoft official device-code flow; no password collection.
- [x] Xbox Live and XSTS exchange.
- [x] Minecraft entitlement and profile checks.
- [x] OS credential vault for access and rotating refresh tokens.
- [x] Refresh Microsoft credentials before launching.
- [x] Persist non-secret account metadata locally.
- [ ] Supply and verify Elarumi's registered Microsoft Entra public-client application.
- [ ] Add robust account recovery, token revocation and multi-account management.
- [ ] Complete end-to-end account and launch testing with real entitled test accounts.

## 0.4 — Content and mod loaders
- [x] Modrinth project search.
- [x] Game-version and loader filtered Modrinth release lookup.
- [x] SHA-1/SHA-512 verification and local SHA-256 records for Modrinth downloads.
- [x] Compatibility-checked JAR staging into a selected instance.
- [x] CurseForge API search/download client (user-provided API key).
- [ ] Wire CurseForge into the native UI and API-key settings.
- [ ] Install and manage Fabric, Quilt, Forge and NeoForge.
- [ ] Resolve mod dependencies, conflicts and required/optional dependencies.
- [ ] Integrate modded launch profiles and test actual mod loading.
- [ ] Safe Bedrock .mcpack/.mcaddon inspection and installation.
- [ ] Malware scanning, provenance UI and quarantine workflow.

## 0.5 — Servers and Bedrock
- [x] Save/remove Java and Bedrock server profiles locally.
- [x] User-triggered Java Edition status ping.
- [x] Read-only discovery of known Bedrock data locations.
- [ ] Bedrock server status/RakNet support.
- [ ] Supported Bedrock install/launch handoff on Windows.
- [ ] Investigate and document official distribution/runtime constraints on Linux/macOS.
- [ ] Bedrock add-on and resource-pack management.

## 0.6 — Client ecosystem
- [ ] Client HUD, modules and keybind framework where permitted by game/mod-loader APIs.
- [ ] Crash log viewer and diagnostic bundles.
- [ ] Update manager with signed metadata and rollback.
- [ ] Accessibility, localization and theme settings.
- [ ] Automated performance benchmarks and regression gates.
- [ ] Windows/Linux/macOS release packaging and notarization/signing.

## 0.7 — Elarumi services
- [ ] Optional account and sync service.
- [ ] Service APIs, role-based access control and audit records.
- [ ] Participating-server moderation integrations.
- [ ] Appeals, transparency and retention controls.
- [ ] Explicit privacy policy, data export and account deletion workflows.
