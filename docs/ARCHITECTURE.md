# Rust Architecture

| Crate | Responsibility |
|---|---|
| `elarumi-core` | Shared domain types and validation |
| `elarumi-launcher` | Native egui/eframe desktop application |
| `elarumi-storage` | Local persistence and OS data paths |
| `elarumi-platform` | Java/Bedrock capability boundaries |
| `elarumi-security` | Artifact hashes and future signature verification |
| `elarumi-api` | Typed boundary to proprietary hosted services |

The launcher interface is native Rust and does not require a JavaScript runtime,
browser engine or webview. Java mod loaders and Bedrock add-ons retain their required
formats and APIs; Rust orchestrates rather than replacing their runtimes.

Planned modules include installation discovery, Java runtime detection, safe process
supervision, server bookmarks, mod catalog clients, dependency resolution, crash-log
analysis, signed release verification and official identity-provider flows.
