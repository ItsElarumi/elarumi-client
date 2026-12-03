# Elarumi Client

**Beyond the Game.** A native, Rust-first Minecraft launcher and client ecosystem for Windows, Linux and macOS.

Elarumi Client is being rebuilt around a clean Rust application architecture. The goal is a small native footprint, predictable resource use, secure process isolation, fast startup, and edition-specific adapters. Elarumi-owned software is Rust; Minecraft's own game engines and required Java/Bedrock runtimes remain the game vendor's components.

## Rewrite direction

- Native desktop interface; no Electron, Chromium or embedded web runtime.
- Rust workspace split into focused crates with explicit interfaces.
- Java Edition adapter: official metadata, runtime selection, dependency verification, launch planning and process supervision.
- Bedrock adapter: separate install/content/runtime integration; never pretend Java mod APIs work on Bedrock.
- Content manager: typed Java mods, resource packs, shaders and Bedrock add-ons.
- Microsoft identity: official browser/device-code flow only; no password collection.
- OS credential vault for secrets; no plaintext token files.
- No telemetry by default. Network requests occur only for a user-requested feature.
- SHA-256 release records, signed update metadata, strict archive/path validation.
- Open-source core; proprietary Elarumi-hosted services remain separate.

## Workspace

| Crate | Responsibility |
|---|---|
| `elarumi-core` | Shared domain types and validation |
| `elarumi-launcher` | Native desktop shell, split into app state, theme and independent page views |
| `elarumi-runtime` | Direct process supervision; never invokes a shell |
| `elarumi-mods` | Edition-aware content manifests and safe destination paths |
| `elarumi-auth` | Authentication boundary and opaque credential-vault handles |
| `elarumi-platform` | Java/Bedrock platform adapters and official metadata |
| `elarumi-storage` | OS application-data paths and local persistence |
| `elarumi-security` | Integrity and trust primitives |
| `elarumi-api` | Boundary to optional Elarumi-hosted services |

## Performance strategy

Release builds use maximum compiler optimization, thin LTO, one codegen unit and symbol stripping. The UI is native Rust. Heavy network and disk operations must run away from the UI thread, use bounded concurrency, stream large files, and avoid repeated hashing of already verified immutable artifacts. Startup should load local state first and defer network work until requested.

We will measure cold startup, idle memory, instance switching, metadata refresh and install throughput on Windows, Linux and macOS before claiming performance wins. Rust alone does not guarantee a faster game; the benchmark target is Elarumi's launcher and services.

## Current status

The v2 rewrite now has a modular native UI shell (thin entry point, isolated application state, shared theme and separate Overview/Instances/Servers/Mods/Settings views), an optimized release profile, direct process-supervision primitives, typed edition-aware content manifests, safe relative-path validation, and an authentication boundary that does not expose secrets. The Java metadata/install adapter remains a transitional foundation while the new service boundaries are completed.

This is not yet a playable or production-ready launcher. The game process supervisor is not yet wired to a complete authenticated Java launch flow. Microsoft OAuth, OS keychain integration, Bedrock integration, mod-provider clients, signed updates and full native UI rewrite remain in progress.

## Build

Install stable Rust with rustup, then:

```bash
cargo run -p elarumi-launcher
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p elarumi-launcher
```

Linux builds may require native X11/Wayland development packages; Windows requires the MSVC build tools; macOS requires Xcode Command Line Tools.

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
