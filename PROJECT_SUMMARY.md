# Project summary

## Goal

Build a native Rust world editor for Horizon, inspired by Axiom's in-game editor. The intended direction is a close functional analogue developed in small, reviewable stages. The first tools are Elevation (Raise, Lower, Flatten, Flatten Up, Flatten Down), Selection, Fill, and Painter. The initial target is single-player.

The installed Axiom 5.5.0 JAR targets Minecraft 26.2 and declares all rights reserved. It is a behavioral reference only. This repository contains no Java implementation or Axiom assets; the Rust implementation is written independently.

## Current state

The repository root is the native project, pinned to Horizon build `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (game 26.3). The pinned SDK is cached locally under `.horizon/sdk/` and is ignored by Git.

### Implemented

- Native Horizon mod manifest, SDK dependency, and English key label.
- Press **Right Shift** (default) or **M** to open the editor. Escape closes it through Horizon's normal screen behavior.
- An Axiom-inspired two-dock editor layout: a compact icon toolbar and tool options on the left, Clipboard/Target Info, Palette, Active Block, History, and World Properties sections on the right. Both dock dividers can be dragged to resize the panels; the world stays visible between them.
- Opening the editor starts a detached observer camera. WASD moves, Space/Shift move vertically, Ctrl speeds up, and middle-mouse drag looks around. Closing with Escape or the editor key returns the player to the camera position, including in Survival.
- Editor elevation edits require a server-tracked open editor session; clicks outside the editor are ignored. The server rejects direct elevation requests without that session.
- Elevation preview outlines the affected one-block surface cells in world-aligned coordinates while the editor is open and the Elevation tool is active. Raise and lower use distinct colors.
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
| `src/lib.rs` | `register` registers the default Right Shift key and M alternate. `client_tick_post` toggles the editor, advances its detached camera, and returns the player when the editor closes. `camera_pose` supplies the observer view. Screen input hooks capture camera movement/look and resize drags. `player_command` tracks editor sessions, requires a session for elevation, applies loaded-column state runs, and performs the server-side camera return. `render_level_stage` draws the live Elevation footprint and selection outline. `screen_render_post` draws the docks. Screen mouse hooks route tool/options clicks, resize the docks, and keep editor mouse input from reaching normal gameplay. |
| `src/ui.rs` | `draw_editor` draws the Axiom-inspired menu/dock layout, four implemented tool icons, tabs, and collapsible sections. `PanelState` tracks the selected tab and collapsed sections. `panel_widths` supplies initial dock sizes. `tool_at` and `right_action` map dock clicks to tools, radius, mode, tab, and collapse actions. `panel_contains` identifies dock input regions. Vector icon helpers draw the implemented tools without bundling Axiom assets. |
| `core::selection` | `BlockPos::new`, `Selection::new`, `Selection::bounds`, `SelectionBounds::contains`, and `SelectionBounds::volume` define inclusive block-space selections. |
| `core::brush` | `BrushShape::contains` tests an integer offset against a sphere, cube, or cylinder. `Falloff::weight` returns a bounded brush weight. |
| `core::elevation` | `apply_elevation` computes a new height for one sample using the selected mode, strength, radius, distance, and falloff. |
| `core::history` | `EditHistory::new`, `record`, `undo`, `redo`, `can_undo`, and `can_redo` manage generic edit batches. `BlockChange` stores a position and before/after values. |
| `core::editor` | `ActiveTool` identifies the four initial tools. `EditorState::set_first_corner` starts or resets a selection, `set_second_corner` sets its opposite corner, and `selection` returns completed bounds. |

## Roadmap

1. **Complete Elevation.** Add configurable continuous strokes, all five height modes, and world-backed undo/redo. Improve detached camera chunk tracking so it can explore beyond the client's loaded area.
3. **Complete Selection and Fill.** Add selection controls, block choice, replacement filters, operation limits, preview, and history.
4. **Add Painter.** Paint the exposed surface with the configured brush shape, material, falloff, and preview.
5. **Grow the editor UI.** Replace the four-tool prototype with the complete Axiom tool set and implement the remaining right-dock widgets, tabs, collapse controls, keyboard controls, and persistent preferences.
6. **Expand terrain tools.** Add smoothing, noise, distortion, roughening, and heightmap workflows after the initial tools are stable.
7. **Verify in Horizon.** Build against the pinned instance, inspect the launcher build log, and verify each interaction in a disposable test world before using it in a normal world.

## Work completed in this checkout

- Read the linked project conversation and recovered the agreed editor direction and first-tool priorities.
- Confirmed the Horizon mod guide requires a Rust native or WebAssembly mod; Fabric JAR files cannot run directly in Horizon.
- Created the native mod package with `cargo horizon-mod new`, pinned to the installed build commit, and fetched that build's SDK.
- Moved the mod manifest and source files to the repository root so Horizon Launcher can install this repository directly.
- Replaced the generated greeting hook with an editor key binding, screen panel, block selection input and outline, and independent core modules.
- Implemented a first working Raise/Lower terrain brush using server-side surface reads and bulk block edits; edits are limited to loaded columns.
- Added a two-sidebar editor, detached observer camera, survival-safe player return, server-validated editor sessions, and a live colored surface-footprint preview.
- Reworked the editor docks toward the Axiom reference, added vector icons for the implemented tools, adjustable side widths, a clickable Raise/Lower mode control, switchable right-dock tabs, and collapsible sections. Target Info now reports the hovered block coordinates.
- Added this project summary and repository overview.

## Current limitation

This is an early development slice, not a complete Axiom port. The current UI only exposes the four tools present in the Rust core, and its dock content is still a functional visual prototype. Elevation currently changes one surface layer per click. The camera currently uses chunks already loaded around the player; moving it far away does not yet request new chunks. The preview likewise shows only columns currently held by the client. Fill and Painter remain UI placeholders.
