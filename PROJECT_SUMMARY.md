# Project summary

## Goal

Build a native Rust world editor for Horizon, inspired by Axiom's in-game editor. The intended direction is a close functional analogue developed in small, reviewable stages. The first tools are Elevation (Raise, Lower, Flatten, Flatten Up, Flatten Down), Selection, Fill, and Painter. The initial target is single-player.

The installed Axiom 5.5.0 JAR targets Minecraft 26.2 and declares all rights reserved. It is a behavioral reference only. This repository contains no Java implementation or Axiom assets; the Rust implementation is written independently.

## Current state

The native project lives in `axiom-horizon/` and is pinned to Horizon build `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (game 26.3). The pinned SDK is cached locally under `axiom-horizon/.horizon/sdk/` and is ignored by Git.

### Implemented

- Native Horizon mod manifest, SDK dependency, and English key label.
- Press **M** in a world to open the mod's in-game editor screen. Escape closes it through Horizon's normal screen behavior.
- A panel with clickable Elevation, Selection, Fill, and Painter tool choices.
- Left and right clicks in Selection mode capture block hits as the two selection corners. Mouse actions are captured while the tool is active, and the selected volume is outlined in the world with depth-tested lines.
- Game-independent selection bounds with inclusive coordinates, containment, and checked volume calculation.
- Sphere, cube, and cylinder brush membership calculations.
- Constant, linear, and smooth falloff weights.
- Elevation calculation modes: Raise, Lower, Flatten, Flatten Up, and Flatten Down.
- Generic undo/redo history batches with a 64-edit default limit.

### Methods and types

| Area | Public methods and behavior |
| --- | --- |
| `src/lib.rs` | `register` registers the M key. `client_tick_post` toggles the editor screen. `mouse_button_pre` records selected block corners and captures selection clicks. `render_level_stage` draws the region outline. `screen_render_post` draws the panel. `screen_mouse_button_pressed_pre` changes the active tool when a tool button is clicked. |
| `src/ui.rs` | `draw_editor` draws the panel and tool labels. `tool_at` maps a pointer position to a tool. `tool_rect` defines tool button bounds. `tool_title` returns the active tool heading. |
| `core::selection` | `BlockPos::new`, `Selection::new`, `Selection::bounds`, `SelectionBounds::contains`, and `SelectionBounds::volume` define inclusive block-space selections. |
| `core::brush` | `BrushShape::contains` tests an integer offset against a sphere, cube, or cylinder. `Falloff::weight` returns a bounded brush weight. |
| `core::elevation` | `apply_elevation` computes a new height for one sample using the selected mode, strength, radius, distance, and falloff. |
| `core::history` | `EditHistory::new`, `record`, `undo`, `redo`, `can_undo`, and `can_redo` manage generic edit batches. `BlockChange` stores a position and before/after values. |
| `core::editor` | `ActiveTool` identifies the four initial tools. `EditorState::set_first_corner` starts or resets a selection, `set_second_corner` sets its opposite corner, and `selection` returns completed bounds. |

## Roadmap

1. **Apply terrain edits safely.** Verify the appropriate Horizon world-write route for single-player, build preview-first operations, and commit only after the preview is accepted.
2. **Complete Elevation.** Add surface sampling and brush interaction for all five height modes, then connect undo and redo to real block changes.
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
- Added this project summary and repository overview.

## Current limitation

This is the first development slice, not a complete Axiom port. The selection tool works, but terrain edits are not yet sent to the world, and operations do not yet have a world-backed preview or undo integration.
