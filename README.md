# Axiom Horizon

A native Rust reimplementation of Axiom's world editor for Horizon. The port is being written independently against Horizon's API.

The mod is pinned to Horizon build `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` and game version `26.3`. Its first milestone is a client editor shell and independent terrain-editing primitives. No Java implementation or Axiom assets are included.

See [PROJECT_SUMMARY.md](PROJECT_SUMMARY.md) for current progress and [docs/AXIOM_PORT.md](docs/AXIOM_PORT.md) for the full feature inventory and port sequence.

## Project layout

The repository root is the Horizon native mod package (`horizon-mod.toml`, `Cargo.toml`, `src/`, `assets/`). Keeping the manifest at the root lets Horizon Launcher install the mod directly from this GitHub repository.

- `src/core/` contains game-independent editor and terrain algorithms.
- `src/ui.rs` draws the in-game editor panels.
- `src/lib.rs` connects Horizon hooks to the editor state.

The SDK cache in `.horizon/sdk/` is generated locally and is excluded from version control. A fresh checkout can fetch the pinned SDK by running a `cargo horizon-mod` command in the repository root.
