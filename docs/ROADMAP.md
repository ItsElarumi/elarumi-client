# Roadmap

## 0.1 — Rust launcher foundation
- [x] Rust workspace and crate boundaries.
- [x] Native cross-platform UI shell.
- [x] Local instance profile creation and JSON persistence.
- [x] Overview, instances, servers, mods and settings screens.
- [x] Privacy-first defaults and CI workflow.
- [x] Configure Windows, Linux and macOS CI matrix (initial run in progress).

## 0.2 — Local launcher operations
- [x] Detect local Java runtimes from environment, PATH and common installation directories.
- [ ] Discover existing Minecraft game installations.
- [ ] Instance cloning, import/export and backups.
- [x] Parse official Mojang Java Edition version manifest metadata.
- [ ] Validate version-specific runtime requirements and launch configuration.
- [ ] Safe process supervision and log capture.
- [ ] Bedrock Windows discovery through documented mechanisms.

## 0.3 — Game launching
- [ ] Official Microsoft authentication integration.
- [ ] Java metadata and asset resolution.
- [ ] Launch Java with supported arguments.
- [ ] Bedrock launch handoff where supported.
- [ ] No proprietary game files bundled in releases.

## 0.4 — Servers and mods
- [ ] Saved server profiles and status probes.
- [ ] Modrinth/CurseForge API integrations subject to terms.
- [ ] Compatibility and dependency resolution.
- [ ] Provenance, hashes and isolated malware scanning.

## 0.5 — Creator and developer studio
- [ ] Crash analysis and log viewer.
- [ ] Mod development profiles.
- [ ] Creator publishing and release channels.
- [ ] Theme/HUD configuration.

## 0.6 — Elarumi online services
- [ ] Secure account service and session design.
- [ ] Proprietary service APIs, RBAC and audit records.
- [ ] Participating-server moderation integrations.
- [ ] Appeals, transparency and retention controls.
