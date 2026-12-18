# Project summary

## Goal

Port the complete feature set of Axiom's in-game world editor to a native Rust mod for Horizon. The port is a clean-room implementation and will proceed by functional systems. The complete inventory and sequence are in [docs/AXIOM_PORT.md](docs/AXIOM_PORT.md). Current behavior facts and open research questions are recorded in [docs/BEHAVIOR_RESEARCH.md](docs/BEHAVIOR_RESEARCH.md). The initial target is single-player.

The installed Axiom 5.5.0 JAR targets Minecraft 26.2 and declares all rights reserved. It is a behavioral reference only. This repository contains no Java implementation or Axiom assets; the Rust implementation is written independently.

## Current state

The repository root is the native project, pinned to Horizon build `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (game 26.3). The pinned SDK is cached locally under `.horizon/sdk/` and is ignored by Git. See [docs/ARCHITECTURE_AUDIT.md](docs/ARCHITECTURE_AUDIT.md) for architecture findings and stabilization status.

### Implemented

- Native Horizon mod manifest, SDK dependency, and English key label.
- Press **Right Shift** (default) to open or close the editor. Escape stays captured while the editor is open.
- An Axiom-inspired two-dock editor layout: a compact icon toolbar and tool options on the left, Clipboard/Target Info, Palette, Active Block, History, and World Properties sections on the right. Both dock dividers can be dragged to resize the panels; the world stays visible between them.
- Opening the editor starts a detached observer camera. WASD moves, Space/Shift move vertically, Ctrl speeds up, and right-mouse drag looks around. Closing with Right Shift returns the player to the camera position, including in Survival.
- Editor elevation edits require a server-tracked open editor session; clicks outside the editor are ignored. The server rejects direct elevation requests without that session.
- Elevation preview outlines the affected one-block surface cells in world-aligned coordinates while the editor is open and the Elevation tool is active. Raise and lower use distinct colors.
- Elevation applies the selected Raise, Lower, Flatten, Flatten Up, or Flatten Down mode on left-click. Right-mouse drag is reserved for camera look. Each click adjusts one surface layer in a circular brush. It reads the loaded surface and writes complete block states through Horizon's server-side bulk edit API; the default radius is 4 and smooth falloff limits changes near the edge.
- Painter applies the default block state from the main hand to the loaded top surface inside a circular radius. Its live preview marks affected surface cells; paint edits also enter the bounded undo/redo history.
- Painter, Elevation, Selection Target Info and their world previews use the actual GUI cursor ray, built from the editor screen coordinates and extracted camera pose. UI panels still capture their own clicks.
- Consecutive left clicks in Selection mode set the first and second corners; the third starts a new selection. Enter confirms, a second Enter clears, and Backspace cancels. The selected volume is outlined in the world with depth-tested lines.
- Press **F** with a confirmed selection to fill it with the default state of the block in the main hand, or air when the hand has no block. The server checks the editor session, dimension, coordinates, block state and volume before applying the edit; one operation is capped at 1,048,576 blocks and 65,536 columns.
- Fill Selection, Painter, and Elevation record original/expected/replacement states in a bounded per-player, per-dimension history. **Ctrl+Z** undoes and **Ctrl+Y** redoes those edits; history refuses to overwrite a block changed after the recorded operation.
- Game-independent selection bounds with inclusive coordinates, containment, and checked volume calculation.
- Sphere, cube, and cylinder brush membership calculations.
- Reusable brush configuration with fractional centers, per-axis radii, rotation, 2D/3D sampling, inner radius, bounded falloff, deterministic enumeration and interpolated strokes.
- Multi-region SelectionSet with cuboid boolean operations, lazy iteration, transforms and explicit region/volume limits, plus a bounded sparse ExplicitBlockSet; the existing two-corner selection remains the active UI model.
- Constant, linear, and smooth falloff weights.
- Elevation calculation modes: Raise, Lower, Flatten, Flatten Up, and Flatten Down.
- Bounded undo/redo history batches; Fill Selection uses a 32-edit and 1,048,576-block snapshot limit.
- Painter maps the heightmap's first-free Y to the actual top surface block for writes, history, and preview.
- Editor close cancels queued, unsent world edits and history requests and clears movement and resize capture.
- Brush falloff returns zero outside its radius, with tests for boundary and invalid inputs.

### Methods and types

| Area | Public methods and behavior |
| --- | --- |
| `src/lib.rs` | `register` registers Right Shift as the editor toggle. `client_tick_post` toggles the editor, advances its detached camera, and returns the player when the editor closes. `camera_pose` supplies the observer view. Screen input hooks capture camera movement/look, resize drags, cursor-targeted tool clicks, Painter/Fill shortcuts and Ctrl+Z/Ctrl+Y history shortcuts. `cursor_block` resolves the shared GUI cursor ray through Horizon `LevelRef::clip`. `player_command` tracks editor sessions, validates elevation, paint, fill and history operations, and performs the server-side camera return. `HorizonOperationWorld` adapts Horizon block reads, bounds and bulk writes; `Mod::apply_and_record` executes and registers edits with rollback handling. `render_level_stage` draws the live brush footprints and selection outline. `screen_render_post` draws the docks and updates viewport size. Screen mouse hooks route tool/options clicks, resize the docks, and keep editor mouse input from reaching normal gameplay. |
| `src/ui.rs` | `draw_editor` draws the Axiom-inspired menu/dock layout, 34-tool icon grid, tabs, collapsible sections, and Selection/Elevation controls. `PanelState` tracks the selected tab, collapsed sections and Elevation dropdown. `panel_widths` supplies initial dock sizes. `tool_at` and `right_action` map dock clicks to tools, radius, mode, tab, and collapse actions. `panel_contains` identifies dock input regions. Vector glyphs are drawn by category without bundling Axiom assets. |
| `core::selection` | `Selection` preserves the UI's inclusive two-corner cuboid. `SelectionSet` stores canonical disjoint cuboids and supports boolean operations, lazy iteration and checked expand/shrink/offset. |
| `core::surface` | `surface_top_block_y` converts a heightmap's first-free Y coordinate to the top surface block coordinate. |
| `core::brush` / `core::brush_engine` | `BrushConfig::sample` evaluates world-space block centers under shape, orientation, inner radius and falloff. `enumerate` returns sorted affected blocks within a cap; `BrushStroke` interpolates centers and merges overlaps by maximum weight. |
| `core::cursor_ray` | `cursor_ray` validates pointer/viewport/camera inputs and returns a normalized world ray from GUI pointer coordinates and camera yaw, pitch, and FOV. |
| `core::elevation` | `apply_elevation` computes a new height for one sample using the selected mode, strength, radius, distance, and falloff. |
| `core::operation` | `PlannedOperation` validates unique coordinates and loaded block states before producing an `EditOperation`. Each `BlockChange` stores the original, expected current, and replacement states. `execute_operation` handles Apply/Undo/Redo and attempts a safe rollback after partial writes. |
| `core::history` | `EditHistory::new` / `with_limits`, `record`, `take_undo` / `take_redo`, `complete_undo` / `complete_redo`, restore operations, and availability checks manage bounded operation stacks. Oversized history entries return an explicit error. |
| `core::editor` | `ActiveTool` identifies all 34 catalogued Axiom tools. `TOOL_CATALOG` supplies each tool's label, category, and implementation status. `EditorState::set_first_corner` starts or resets a selection, `set_second_corner` sets its opposite corner, and `selection` returns completed bounds. |

## Roadmap

The complete port sequence, grouped by shared foundations and editor feature systems, is maintained in [docs/AXIOM_PORT.md](docs/AXIOM_PORT.md). Task 003 provides a reusable Brush Engine and SelectionSet; existing Painter, Elevation and Fill paths remain on their current algorithms. The next work should integrate the engine into Painter or Elevation only with an explicit behavior-preserving plan, then add missing Selection UI interactions. Feature validation is deferred until the user runs the game.

## Work completed in this checkout

- Read the linked project conversation and recovered the agreed editor direction and first-tool priorities.
- Confirmed the Horizon mod guide requires a Rust native or WebAssembly mod; Fabric JAR files cannot run directly in Horizon.
- Created the native mod package with `cargo horizon-mod new`, pinned to the installed build commit, and fetched that build's SDK.
- Moved the mod manifest and source files to the repository root so Horizon Launcher can install this repository directly.
- Replaced the generated greeting hook with an editor key binding, screen panel, block selection input and outline, and independent core modules.
- Implemented a first working Raise/Lower terrain brush using server-side surface reads and bulk block edits; edits are limited to loaded columns.
- Added a two-sidebar editor, detached observer camera, survival-safe player return, server-validated editor sessions, and a live colored surface-footprint preview.
- Reworked the editor docks toward the Axiom reference, added a 34-tool icon grid with implemented entries marked, adjustable side widths, an Elevation mode dropdown, switchable right-dock tabs, and collapsible sections. Target Info reports hovered block coordinates.
- Catalogued all editor tools and major selection, clipboard, mask, builder, operation, world-property, blueprint, annotation and capability systems for the complete port in `docs/AXIOM_PORT.md`.
- Added server-validated Fill Selection using the main-hand block, with inclusive volume bounds and size limits.
- Connected Fill Selection to bounded per-player undo/redo history with Ctrl+Z/Ctrl+Y and state-conflict checks.
- Added Painter for the loaded surface with a circular footprint preview and held-block palette; Painter operations share the same undo/redo history.
- Audited the architecture and pinned SDK in `docs/ARCHITECTURE_AUDIT.md`; documented behavior and open questions in `docs/BEHAVIOR_RESEARCH.md`.
- Corrected Painter's surface Y mapping, bounded falloff to the brush radius, and canceled queued operations and input capture when the editor closes.
- Added the shared planning, validation, execution, rollback, and history path for Fill Selection, Painter, and all Elevation modes.
- Added `BrushConfig`, deterministic world-space sampling/enumeration, interpolated `BrushStroke`, and bounded `SelectionSet` boolean/transform operations.
- Investigated and corrected the camera-center versus cursor-ray mismatch in tool input, preview, and Target Info; runtime verification remains pending.
- Corrected the horizontal pointer-ray basis, added movement key tracking via Horizon's window input hook, made Right Shift close the editor while Escape is captured, and added a live first-corner selection preview.
- Added Enter-confirmed selections, Fill from F, and independent clipped scrolling for both side panels; reduced their minimum width to 132 GUI pixels. Editor ticks now run while its overlay is open so movement and queued edits can be processed.
- Corrected A/D camera strafe to screen-right convention, made empty-hand Fill use air, and made Enter toggle between confirming and clearing a selection.
- Added this project summary and repository overview.

## Current limitation

This is an early development slice, not a complete Axiom port. The UI catalogs all 34 tools, but only Selection, Elevation and a basic surface Painter perform world edits; Fill is available for a completed selection. Clipboard, additional tools and Axiom's full world-property systems remain planned. Fill, Painter and Elevation use shared bounded undo/redo history. Elevation changes one surface layer per click. The camera currently uses chunks already loaded around the player; moving it far away does not yet request new chunks. The preview likewise shows only columns currently held by the client. The pinned Horizon SDK has no 2D text-scale or native cursor-shape request in its GUI drawing API, so dock typography cannot be independently scaled and the resize hover currently shows an inline ↔ hint.
