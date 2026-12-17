# Axiom Horizon

A native Rust world editor for Horizon, developed as a clean-room implementation inspired by the feature set of Axiom for Java Minecraft.

The mod is pinned to Horizon build `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` and game version `26.3`. Its first milestone is a client editor shell and independent terrain-editing primitives. No Java implementation or Axiom assets are included.

See [PROJECT_SUMMARY.md](PROJECT_SUMMARY.md) for the current feature inventory, method descriptions, progress, and roadmap.

## Project layout

- [`axiom-horizon/`](axiom-horizon/) contains the Horizon native mod.
- `axiom-horizon/src/core/` contains game-independent editor and terrain algorithms.
- `axiom-horizon/src/ui.rs` draws the in-game editor panel.
- `axiom-horizon/src/lib.rs` connects Horizon hooks to the editor state.

The SDK cache in `axiom-horizon/.horizon/sdk/` is generated locally and is excluded from version control. A fresh checkout can fetch the pinned SDK by running a `cargo horizon-mod` command in `axiom-horizon/`.
