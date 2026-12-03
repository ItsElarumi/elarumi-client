# Elarumi Client v2 — Rust-native architecture

## Objective

Rebuild all Elarumi-owned launcher/client functionality as a native Rust application. This does not reimplement proprietary Minecraft game engines: Java Edition still needs a compatible Java runtime and Bedrock uses its supported runtime/package model.

## Application layers

```text
Native UI (egui)
    |
Application state / commands
    |
    +-- Core domain and validation
    +-- Instance and profile service
    +-- Java Edition adapter ---- Java runtime + official metadata
    +-- Bedrock adapter --------- supported Bedrock installation model
    +-- Content manager --------- mods / packs / shaders / add-ons
    +-- Identity service -------- Microsoft official OAuth
    +-- Runtime supervisor ------ direct process lifecycle
    +-- Storage ----------------- OS data dirs + credential vault
    +-- Update / integrity ------ signed metadata + SHA-256
    |
Optional Elarumi hosted services (separate proprietary boundary)
```

## Crate responsibilities

- `elarumi-core`: platform-independent models, validation, errors and events.
- `elarumi-launcher`: native desktop presentation split into `app/state.rs`, `app/theme.rs` and independent page views; UI state must not own download or launch logic.
- `elarumi-runtime`: direct OS process creation, status, logs, cancellation and exit reporting. Never shell-interpolates arguments.
- `elarumi-platform`: Java and Bedrock adapters. Runtime-specific behavior is isolated here.
- `elarumi-mods`: provider-neutral content manifests, compatibility checks and safe paths.
- `elarumi-auth`: OAuth protocol boundary and opaque credentials. Password entry is forbidden.
- `elarumi-storage`: versioned local state, atomic writes and OS-specific directories.
- `elarumi-security`: hashes, signatures, archive inspection and trust decisions.
- `elarumi-api`: typed client for optional hosted services.

## Performance rules

1. Native UI only; no embedded browser runtime for application rendering.
2. Keep UI frames free of blocking I/O, hashing and process waits.
3. Use bounded worker pools and bounded download concurrency.
4. Stream large artifacts to temporary files; verify before atomic promotion.
5. Cache immutable verified artifacts by digest and avoid redundant work.
6. Avoid unbounded in-memory asset collections; process manifests incrementally.
7. Use release LTO and optimization, but benchmark before asserting improvements.
8. Track cold start, idle RSS, peak install memory, install throughput and frame-time.

## Security rules

- Spawn executable paths with argument arrays; never use a shell.
- Validate every downloaded URL against the expected provider and HTTPS.
- Validate archive paths, entry counts, expanded sizes and symlink behavior.
- Store refresh/access tokens only through an OS credential vault.
- Redact credentials and personally identifying values from diagnostics.
- No telemetry by default.
- Verify signed update manifests before applying updates.

## Current implementation boundary

The new workspace currently includes a process supervisor primitive, content manifest/path validation and an opaque credential-vault handle boundary. These are foundations, not complete features. The launcher UI has been rebuilt into a modular native shell with separate state, theme and page-view modules. The Java metadata/install adapter remains transitional and must be moved behind application commands. CI must pass on all three desktop operating systems before these components are treated as stable. CI must pass on all three desktop operating systems before these components are treated as stable.
