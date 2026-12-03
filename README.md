# Elarumi Client

**Beyond the Game.** A Rust-first, cross-platform Minecraft launcher and ecosystem.

Target platforms: Windows, Linux and macOS. Licensing direction: open-source core, with proprietary Elarumi-operated services kept in separate service repositories.

## Rust-first architecture

- `elarumi-launcher`: native desktop launcher UI using egui/eframe.
- `elarumi-core`: shared domain models and profile operations.
- `elarumi-storage`: local app data and JSON persistence.
- `elarumi-platform`: platform/edition capability boundaries.
- `elarumi-security`: SHA-256, release integrity primitives and trust models.
- `elarumi-api`: typed API boundary for future Elarumi-hosted services.

The launcher UI and application logic are Rust. Java Edition mod loaders and Bedrock add-ons retain their required platform-specific formats and APIs; Rust orchestrates and manages them rather than replacing their runtime requirements.

## Current foundation

- Native Rust desktop UI with Overview, Instances, Servers, Mods and Settings.
- Create and persist local launcher profiles.
- Detect installed Java runtimes through `JAVA_HOME`, `PATH` and common OS install locations; show discovered versions and executable paths in Instances.
- Fetch the official Mojang Java Edition version manifest on demand, showing latest release/snapshot and available version count.
- Install the official Java client JAR, common platform-applicable libraries and indexed asset objects after validating Mojang's SHA-1 and size metadata; calculate and display a local SHA-256 digest for the client JAR.
- Local application data directory per operating system.
- Dark Elarumi-purple visual identity.
- Privacy-first defaults: no telemetry, no account connection, no background calls.
- Rust modules and workspace boundaries for later features.
- GitHub Actions formatting, lint and test workflow.

This is a development foundation, not yet a playable Minecraft launcher. Java discovery is read-only and does not install, download or modify runtimes. Mojang version metadata is fetched only after the user presses the check button. The client JAR download is user-initiated and stored under the Elarumi Client app data directory. Microsoft sign-in and process execution are not implemented yet. Platform-specific native classifiers are downloaded and extracted with archive path checks, metadata exclusions and decompression-size limits. The platform crate now prepares a verified Java classpath, checks the required Java major version, and resolves modern Mojang JVM/game argument placeholders when the caller supplies authenticated launch variables. The dependency installer currently handles common library artifacts and indexed asset objects; native classifiers and advanced rule conditions remain outstanding. It does not download game binaries, authenticate Microsoft accounts, launch games, connect to servers, or install third-party mods yet.

## Requirements

Install Rust stable using rustup. On Linux, install your distribution's native graphics development packages required by eframe/winit (X11/Wayland). On Windows install the Visual Studio C++ build tools. On macOS install Xcode Command Line Tools.

## Run

```bash
cargo run -p elarumi-launcher
```

## Quality checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Build release binary

```bash
cargo build --release -p elarumi-launcher
```

## Project principles

1. Never bundle proprietary Minecraft game files.
2. Use official authentication flows; never collect Microsoft passwords.
3. Keep Java and Bedrock integration separate behind typed adapters.
4. Make telemetry opt-in and redact secrets from logs.
5. Restrict moderation to Elarumi services and participating servers.
6. Require evidence, scoped reasons, audit trails and appeals for enforcement.
7. Avoid covert hardware fingerprinting and invasive device identification.
8. Verify signed release metadata and publish SHA-256 hashes.

## Licensing

The open-source core is MIT licensed. Elarumi-hosted services, service infrastructure and separately identified brand assets may use separate proprietary terms. Third-party mods and assets remain governed by their own licenses.
