# Elarumi Client

**Beyond the Game.** A native, Rust-first Minecraft launcher and client ecosystem for Windows, Linux and macOS.

Elarumi Client is being rebuilt around a clean Rust application architecture. Elarumi-owned application code is Rust; Minecraft's own game engines and required Java/Bedrock runtimes remain the game vendor's components.

## Rewrite direction

- Native desktop interface; no Electron, Chromium or embedded web runtime.
- Rust workspace split into focused crates with explicit interfaces.
- Java Edition: official metadata, verified dependencies, compatible Mojang Java runtime provisioning, launch argument resolution and direct process supervision.
- Bedrock: separate data discovery and content/runtime integration; never pretend Java mod APIs work on Bedrock.
- Content manager: Modrinth and CurseForge provider clients, compatibility metadata and checksum verification.
- Microsoft identity: official device-code flow, Xbox Live/XSTS exchange, Minecraft entitlement/profile checks and rotating refresh tokens.
- Access and refresh credentials stored in the operating system credential vault.
- No telemetry by default. Network requests occur only for a user-requested feature.
- Open-source core; proprietary Elarumi-hosted services remain separate.

## Workspace

| Crate | Responsibility |
|---|---|
| `elarumi-core` | Shared domain types and validation |
| `elarumi-launcher` | Native desktop shell, app state, theme and page views |
| `elarumi-runtime` | Direct process supervision; never invokes a shell |
| `elarumi-mods` | Modrinth/CurseForge clients, manifests, compatibility and verified downloads |
| `elarumi-auth` | Microsoft device-code authentication, Xbox/Minecraft token exchange and OS vault |
| `elarumi-platform` | Java/Bedrock platform adapters, verified Mojang runtime provisioning, official metadata and server status protocol |
| `elarumi-storage` | OS application-data paths, profiles, servers, backups and account metadata |
| `elarumi-security` | Integrity and trust primitives |
| `elarumi-api` | Boundary to optional Elarumi-hosted services |

## Implemented in the current rebuild

- Native Overview, Instances, Servers, Mods and Settings screens.
- Local instance and server profiles, metadata export/import helpers and local metadata backups.
- Java runtime discovery and official Mojang version metadata, client, library, asset, native and logging downloads with integrity checks.
- Automatic Java runtime provisioning from Mojang's runtime manifest when no compatible local runtime is available; downloads are bounded, SHA-1 verified, safely staged and cached for offline launches.
- Microsoft device-code sign-in, Xbox Live/XSTS exchange, Minecraft ownership/profile checks, token refresh and OS credential storage. Requires an Elarumi-registered Microsoft Entra public-client application ID.
- Java launch planning wired to the Rust process supervisor. Launch requires a signed-in Minecraft Java account and a completed official game download; a compatible Java runtime is selected locally or installed from Mojang metadata in the background.
- Modrinth search, game-version/loader filtering and verified JAR installation into the selected instance's mods directory.
- CurseForge API search/download client; users must supply their own API key.
- Saved Java/Bedrock server entries and explicit Java server status pings.
- Read-only discovery of known Bedrock data locations.

## Known limitations — not production-ready yet

- Microsoft application registration is not supplied by this repository. Set `ELARUMI_MICROSOFT_CLIENT_ID` or enter the public-client ID in Settings.
- Java runtimes are detected, not automatically provisioned.
- Fabric/Quilt/Forge/NeoForge loader installation and modded launch integration are not complete. Modrinth JARs can be staged, but the vanilla launch path does not load them by itself.
- CurseForge has a provider client but is not yet wired into the native mod UI.
- Bedrock is currently discovery-only. This project does not yet install, launch or modify the official Bedrock application.
- Server status ping currently supports Java Edition only; Bedrock/RakNet status is not implemented.
- No auto-updater, signed release manifest, malware scanning pipeline, crash viewer or hosted Elarumi services are complete.
- The cross-platform CI run must pass before this code is treated as validated on Windows, Linux and macOS.

## Performance strategy

Release builds use maximum compiler optimization, thin LTO, one codegen unit and symbol stripping. Heavy network and disk operations run away from the UI thread; provider downloads have size limits and checksum verification. We will measure cold startup, idle memory, instance switching, metadata refresh and install throughput on Windows, Linux and macOS before claiming performance wins. Rust alone does not guarantee a faster game; the benchmark target is Elarumi's launcher and services.

## Build

Install stable Rust with rustup, then:

```bash
cargo run -p elarumi-launcher
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p elarumi-launcher
```

Linux builds require pkg-config, libdbus-1 development headers for the Secret Service credential backend, and the native X11/Wayland development packages used by eframe. Windows requires the MSVC build tools; macOS requires Xcode Command Line Tools.

## Principles

1. Never bundle proprietary Minecraft game files.
2. Never collect Microsoft passwords.
3. Keep Java and Bedrock runtimes and content formats separate.
4. Never silently install or execute third-party content.
5. Keep telemetry off unless the user explicitly opts in.
6. Keep secrets out of logs and ordinary configuration files.
7. Restrict enforcement to Elarumi-operated or participating services.
8. Make moderation reviewable, scoped and appealable.

## Licensing

The open-source core is MIT licensed. Elarumi-hosted services and separately identified brand assets may use separate terms. Third-party mods, libraries and assets retain their own licenses.
