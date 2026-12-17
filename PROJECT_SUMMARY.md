# Project summary

## Goal

Build a native Rust world editor for Horizon, inspired by Axiom's in-game editor. The intended direction is a close functional analogue developed in small, reviewable stages. The first tools are Elevation (Raise, Lower, Flatten, Flatten Up, Flatten Down), Selection, Fill, and Painter. The initial target is single-player.

The installed Axiom 5.5.0 JAR targets Minecraft 26.2 and declares all rights reserved. It is a behavioral reference only. This repository contains no Java implementation or Axiom assets; the Rust implementation is written independently.

## Current state

The native project lives in `axiom-horizon/` and is pinned to Horizon build `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (game 26.3). The pinned SDK is cached locally under `axiom-horizon/.horizon/sdk/` and is ignored by Git.

### Implemented

- Native Horizon mod manifest, SDK dependency, and English key label.
- Press **Right Shift** (default) or **M** to open the editor. Escape closes it through Horizon's normal screen behavior.
- A dock-inspired editor panel with clickable Elevation, Selection, Fill, and Painter choices, plus Elevation radius controls.
- Elevation left-click raises and right-click lowers a circular terrain brush by one block. It reads the loaded surface and writes complete block states through Horizon's server-side bulk edit API; the default radius is 4 and smooth falloff limits changes near the edge.
- Left and right clicks in Selection mode capture block hits as the two selection corners. Mouse actions are captured while the tool is active, and the selected volume is outlined in the world with depth-tested lines.
- Game-independent selection bounds with inclusive coordinates, containment, and checked volume calculation.
- Sphere, cube, and cylinder brush membership calculations.
- Constant, linear, and smooth falloff weights.
- Elevation calculation modes: Raise, Lower, Flatten, Flatten Up, and Flatten Down.
- Generic undo/redo history batches with a 64-edit default limit.

### Methods and types

| Area | Public methods and behavior |
| --- | --- |
| `src/lib.rs` | `register` registers the default Right Shift key and M alternate. `client_tick_post` toggles the editor. `mouse_button_pre` sends Elevation operations and records selection corners. `player_command` validates private edit commands and applies loaded-column state runs. `render_level_stage` draws the selection outline. `screen_render_post` draws the panel. `screen_mouse_button_pressed_pre` handles tool and radius controls. |
| `src/ui.rs` | `draw_editor` draws the editor toolbar and Elevation options. `tool_at` maps screen coordinates to `UiAction::Tool` or `UiAction::Radius`. `tool_name` supplies labels. |
| `core::selection` | `BlockPos::new`, `Selection::new`, `Selection::bounds`, `SelectionBounds::contains`, and `SelectionBounds::volume` define inclusive block-space selections. |
| `core::brush` | `BrushShape::contains` tests an integer offset against a sphere, cube, or cylinder. `Falloff::weight` returns a bounded brush weight. |
| `core::elevation` | `apply_elevation` computes a new height for one sample using the selected mode, strength, radius, distance, and falloff. |
| `core::history` | `EditHistory::new`, `record`, `undo`, `redo`, `can_undo`, and `can_redo` manage generic edit batches. `BlockChange` stores a position and before/after values. |
| `core::editor` | `ActiveTool` identifies the four initial tools. `EditorState::set_first_corner` starts or resets a selection, `set_second_corner` sets its opposite corner, and `selection` returns completed bounds. |

## Roadmap

1. **Complete Elevation.** Add dimension-aware editing, configurable continuous strokes, all five height modes, and world-backed undo/redo.
3. **Complete Selection and Fill.** Add selection controls, block choice, replacement filters, operation limits, preview, and history.
4. **Add Painter.** Paint the exposed surface with the configured brush shape, material, falloff, and preview.
5. **Grow the editor UI.** Add settings panels, keyboard controls, operation feedback, and persistent preferences.
6. **Expand terrain tools.** Add smoothing, noise, distortion, roughening, and heightmap workflows after the initial tools are stable.
7. **Verify in Horizon.** Build against the pinned instance, inspect the launcher build log, and verify each interaction in a disposable test world before using it in a normal world.

## Work completed in this checkout

- Read the linked project conversation and recovered the agreed editor direction and first-tool priorities.
- Confirmed the Horizon mod guide requires a Rust native or WebAssembly mod; Fabric JAR files cannot run directly in Horizon.
- Created `axiom-horizon/` with `cargo horizon-mod new`, pinned to the installed build commit, and fetched that build's SDK.
- Replaced the generated greeting hook with an editor key binding, screen panel, block selection input and outline, and independent core modules.
- Implemented a first working Raise/Lower terrain brush using server-side surface reads and bulk block edits; edits are currently limited to the Overworld and loaded columns.
- Added this project summary and repository overview.

## Current limitation

This is an early development slice, not a complete Axiom port. Elevation currently changes one surface layer per click, only in loaded Overworld columns; previews, continuous strokes, other dimensions and world-backed undo are not implemented yet. Fill and Painter remain UI placeholders.
