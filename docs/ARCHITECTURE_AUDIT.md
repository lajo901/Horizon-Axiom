# Architecture Audit

Audit date: 2026-12-18. This report describes the Rust source and the pinned Horizon SDK. The launcher and game were not started. Findings A-01, A-02, A-06, and the history-label part of A-09 received the minimal fixes listed below; compilation and test results are recorded after verification.

## Summary

The project is a small native Horizon mod with a useful separation between a few pure data/algorithm modules and Horizon hooks. It is not yet a general editor architecture: `Mod` owns the editor, UI state, camera, pending requests, session set and history; `src/lib.rs` also implements three world-edit paths directly. The UI calls the tool catalog, but the catalog is not a lifecycle or operation registry.

The initial audit found two concrete correctness issues that needed stabilization before adding more tools:

1. Painter uses the heightmap's first free Y as its write position, although the SDK documents the visible surface block at `height - 1`. The same off-by-one appears in its preview and the position stored for history.
2. Pending edit queues are not cleared when the editor closes. If a close happens before the next open-screen tick drains a queue, a queued operation can survive and run in a later editor session.

Other significant gaps are the lack of continuous brush strokes, per-block synchronous reads for large fills, limited integration-test coverage, no persistent settings, and UI controls that are currently static placeholders.

## Current architecture

```mermaid
flowchart TD
  H[Horizon Hooks] --> M[Mod state in src/lib.rs]
  I[Screen input hooks] --> U[UI hit routing in src/ui.rs]
  U --> E[EditorState and PanelState]
  I --> Q[Pending edit queues]
  T[Client tick] --> Q
  Q --> C[Client chat commands]
  C --> P[Server player_command hook]
  P --> S[Session checks]
  P --> W[Horizon ServerHost world APIs]
  P --> R[Per-player/per-dimension history]
  V[Render hooks] --> Wc[Horizon ClientHost reads]
  V --> G[World preview geometry]
  V --> U
  E --> Core[Pure core modules]
  P --> Core
```

### Component map

| Component | Responsibilities and public surface | Dependencies, reuse and limits |
| --- | --- | --- |
| `src/lib.rs` / `Mod` | Implements Horizon `Hooks`; registers the Right Shift editor key; owns camera, editor, tool radius/mode, sessions, queues and history. `player_command` handles session, return, Fill, Painter, Elevation and history commands. | Depends on `ClientHost`, `ServerHost`, UI and core. Tool-specific parsing remains in hook code. The three edit tools share an operation adapter and executor; cursor targeting uses a pure ray helper and client `LevelRef::clip`. |
| Input routing in `src/lib.rs` | Screen key, mouse press/release and drag hooks route panel, camera and tool input. | Press queues one-shot Selection/Elevation/Painter actions; there is no continuous stroke state. Queued work is canceled on editor close; switching tools does not cancel a queued click. Mouse releases are captured for all three buttons. |
| `src/ui.rs` | `draw_editor`, `tool_at`, `right_action`, `panel_contains`, `panel_widths`; draws both docks, 34 icon cells, tool options, tabs and sections. | Draw code and hit regions duplicate layout constants. Only Elevation dropdown, radius, tabs, collapse and tool cells are interactive. Top menu, clipboard, palette, active block, history and world properties are largely static. |
| `core::editor` | `ActiveTool`, `ToolCategory`, `ToolDefinition`, `TOOL_CATALOG`, and two-corner `EditorState`. | Catalog stores only a boolean `implemented`; it has no settings, lifecycle, activation/deactivation, preview or operation contract. Three tools are marked implemented even though they are partial. |
| `core::selection` | Inclusive `Selection`, normalized bounds plus bounded `SelectionSet` with exact cuboid booleans, lazy iteration and checked transforms; sparse `ExplicitBlockSet`. | Pure; the existing UI still uses one cuboid. Region representation is exact but adjacent boxes are not merged. Masks are absent. |
| `core::brush` / `core::brush_engine` | Legacy integer membership and weights plus `BrushConfig`, world-space sample/enumeration and `BrushStroke`. | Pure and tested, but existing Painter/Elevation still use their current loops. Stroke overlap uses maximum weight; arbitrary stroke-to-world editing is not wired. |
| `core::elevation` | Five modes, names used in commands, and a one-sample `apply_elevation`. | Pure and reusable. Caller hardcodes strength and Smooth falloff. No stroke/rate/smoothing/height settings. |
| `core::operation` | `PlannedOperation`, `EditOperation`, `BlockChange`, `OperationWorld`, and `execute_operation` model dimension-scoped planning, validation, execution and rollback. | Pure apart from the `OperationWorld` adapter. Each change stores original, expected and replacement states. The SDK API exposes a dimension identifier but no stable save UUID here; player ID and logout cleanup scope the history map. |
| `core::history` | Stores whole operations on bounded undo/redo stacks and moves entries through an in-flight transition without cloning them. | Pure and reusable. Fill, Painter and Elevation use it. Oversized entries return an error. Limits count operations and block changes, not exact heap bytes; no persistence or stroke grouping. |
| Horizon access | Client reads camera, GUI cursor, screen dimensions, client surface heights and clips cursor rays; server reads columns/block states and applies `BlockEdit`. | Calls are made by hook code. SDK provides `ClientHost::cursor`, `ScreenView`, `Camera`, `LevelRef::clip`, `surface_heights`, `read_columns`, individual `block_state`, `level_is_loaded`, `edit_blocks`, and biome read/write methods. `read_columns` is heightmap-relative, not an arbitrary region read. `clip` does not load chunks; `edit_blocks` skips unloaded columns and does not run neighbor updates or drops. |
| Manifest and settings | `horizon-mod.toml` pins Horizon/game and declares registry capability. English key labels are in `assets/axiom_horizon/lang/en_us.json`. | No editor settings are persisted. In-memory state resets with the mod. Unit tests cover surface mapping, brush falloff, operation validation/execution, history and partial rollback; UI, input lifecycle and real Horizon integration remain untested. |

## Verified feature state

- Editor toggle key: Right Shift. M is no longer registered. A custom screen is opened and a detached camera pose is supplied while it remains open.
- Left/right docks are drawn; their borders can be resized. WASD, Space, Shift, Ctrl and middle drag are routed to camera movement/look.
- Selection stores two block positions, derives inclusive bounds and draws a cuboid outline. LMB starts/replaces the first corner; RMB sets the second.
- Elevation has five mode values, radius 1–32, one click per operation and a world preview. The current server write is one surface-layer change per affected column; it is not a continuous stroke. All modes are recorded in shared history.
- Painter queues one click using the main-hand placeable block and a circular set of surface columns. Pointer targeting now uses the cursor ray; game verification is pending.
- Fill Selection uses F while Selection is active; it validates the open session, inclusive bounds, dimension, state, loaded blocks and caps the request at 1,048,576 blocks and 65,536 columns. It scans individual block positions before issuing one bulk write.
- Ctrl+Z/Ctrl+Y applies history for Fill, Painter and Elevation. Conflict checks compare each current block against the operation's expected state. Histories are in-memory and scoped by player and dimension.
- The main menu labels, clipboard contents, palette swatches, active-block panel and world-property rows do not yet perform their apparent functions. The “Ctrl+C to copy selection” hint is not backed by a key handler.

## Findings and recommended changes

Severity uses **Critical**, **Important**, **Optional**, and **Not currently necessary**.

### A-01 — Painter target and preview are one block too high — Critical (resolved)

The SDK defines a surface height as one above the highest counted block. `read_columns(..., (1, 1))` returns the block at `height - 1` first, then the block at `height`. Painter reads that first block as `before`, but records and writes at `y = height`; its preview draws at `height + 1.01`. This means the code places above the surface and records the old surface state at the wrong coordinate, so undo cannot restore the intended surface.

- Affected: `src/lib.rs` Painter server operation and `render_level_stage`; `PROJECT_SUMMARY.md` and `docs/AXIOM_PORT.md` claims.
- Resolution: Painter now maps the heightmap's first-free Y to `height - 1` for writes/history and draws the preview on that block's top face. A pure coordinate helper and regression tests cover this mapping.
- Breaking: no.
- Verification: add a pure coordinate regression test; compilation is not an in-game confirmation. Game verification remains deferred by the user.

### A-02 — Pending edits survive editor close — Critical (resolved for close and startup failure)

`pending_edits`, `pending_fills`, `pending_paints` and `pending_history` are drained only while the editor screen is open. The close-key path takes the camera and closes the screen before draining them; the implicit screen-close path also returns without draining. A request left in one of these vectors can therefore execute after a later open.

- Affected: `src/lib.rs` close/return paths and all four queues.
- Resolution: explicit close, implicit screen close, and client-side editor/session startup failures clear all four pending queues, movement keys, and resize drag state. The server logout hook removes that player's session/history; it does not indiscriminately clear the shared client queues.
- Breaking: no; this defines closing as cancellation of work not yet sent to the server.
- Verification: add a queue-lifecycle unit test if queue state is extracted into a small pure helper; otherwise source-level review plus `cargo check`. Do not launch the game.

### A-03 — Elevation was missing from Undo/Redo — Important (resolved)

Elevation previously called `edit_blocks` without capturing states or registering history.

- Affected: `src/lib.rs` Elevation command, `core::operation`, `core::history`, history label.
- Resolution: all Elevation modes now use the same `EditOperation` and bounded history as Fill and Painter, with mode-specific labels and exact original/replacement block states.
- Breaking: no external API change.
- Verification: unit tests exercise shared apply/undo/redo and conflict checks; later validate in game when authorized.

### A-04 — World writes were duplicated and partial failures were not handled — Important (partially resolved)

Initially Fill, Painter and Elevation each built `BlockEdit` independently, Fill and Painter separately recorded history, and partial changed counts were not handled. Tool-specific command parsing and planning remain separate, but the tools now share `PlannedOperation` validation, `EditOperation` execution, the Horizon adapter, rollback, and history registration. Elevation coordinates now use the same world/build-height bounds as Fill.

- Affected: `src/lib.rs`, `core::history`, future `core::operation` / world adapter.
- Resolution: introduced the minimal dimension-scoped operation model and adapter. The executor checks returned change counts, reads back affected positions after partial writes, restores only positions still matching the operation's target state, and retains only confirmed residual changes. The SDK does not promise atomic writes or identify skipped coordinates, so rollback is best-effort.
- Breaking: no external API; internal refactor should preserve command behavior.
- Verification: unit tests cover validation, execution, rollback, and history conflicts; `cargo check`; no game launch.

### A-05 — Large Fill performs up to one million individual reads — Important

Fill checks every position by calling `LevelRef::block_state` once per block on the server tick, then writes with bulk `edit_blocks`. A max-size Fill can therefore make a million synchronous host calls before changing the world.

- Affected: `src/lib.rs` Fill path and Horizon world adapter.
- Recommendation: retain the explicit volume cap; profile in an authorized later test, then chunk work or use a better SDK read if available. `read_columns` is surface-relative and is not a general arbitrary-region read.
- Breaking: no.
- Verification: unit-test sizing and chunking boundaries; measure only in a later user-run game test.

### A-06 — Brush radius/falloff contract is incomplete — Important (resolved)

`BrushShape::contains` is not used by Painter or Elevation. The new `BrushConfig::sample` combines shape, boundary and falloff; legacy callers still invoke falloff separately.

- Affected: `src/core/brush.rs`, `src/core/elevation.rs`, future brush consumers.
- Resolution: every falloff now returns zero beyond radius, preserves the zero-radius center behavior, and has boundary/invalid-input tests. The reusable sampler also combines shape and falloff; existing tools have not been migrated.
- Breaking: values outside radius change from 1 to 0, which is the expected bounded-brush contract.
- Verification: tests for all falloffs at center, inside, boundary, outside, zero radius and invalid inputs.

### A-07 — Tool completion status is too coarse — Important

`ToolDefinition.implemented: bool` marks Selection, Elevation and Painter green even though Selection lacks clear/boolean operations, Elevation lacks continuous strokes/settings, and Painter is a basic surface click. It cannot express research, partial implementation or validation.

- Affected: `src/core/editor.rs`, `src/ui.rs`, docs.
- Recommendation: replace the boolean with a small status enum (NotStarted, ResearchRequired, Partial, Complete) and do not use Complete until the Definition of Done is met.
- Breaking: internal source API only.
- Verification: a catalog consistency test and UI mapping test.

### A-08 — Input routing has no unified pointer lifecycle — Important (partially resolved)

Tool edits are applied from mouse-down events. There is no common pointer state, drag interpolation, stroke grouping or cancellation callback. Middle-button press/drag/release are captured for camera look; only LMB/RMB can queue current tool actions.

- Affected: input hooks in `src/lib.rs`, future brush engine.
- Resolution: middle-button release is now captured symmetrically with its camera drag; closing clears queued work and captured resize/movement state. There is still no common pointer router, drag interpolation, stroke grouping, or tool-switch cancellation state.
- Breaking: no external API; interaction behavior is clarified.
- Verification: unit tests for router transitions; manual validation deferred.

### A-09 — UI controls advertise functionality they do not have — Important (partially resolved)

Clipboard says Ctrl+C, but there is no Ctrl+C handler. Most top-menu labels, clipboard, palette, Active Block, History contents and World Properties rows are static. The history panel lists Fill, Painter and Elevation but does not show actual operation entries.

- Affected: `src/ui.rs`, screen key handling and `PROJECT_SUMMARY.md`.
- Resolution: the history panel now says “Fill, Painter, and Elevation edits.” Other controls listed above remain placeholders and should be handled alongside their implementations.
- Breaking: no.
- Verification: hit-target mapping tests where practical; no game launch.

### A-10 — Limited automated tests and no persisted editor settings — Important (partially resolved)

The initial repository had no tests. Editor state/radius/mode/panel sizes/history are in-memory `Mutex` fields. Pure tests cover surface mapping, brush falloff/configuration/sampling/strokes, selection booleans/transforms, operation validation/execution, history transitions/limits, and partial rollback. UI, input, and real Horizon integration tests remain absent.

- Affected: core modules, `Mod`, settings/storage integration.
- Recommendation: continue adding focused core tests. Investigate Horizon's supported settings/storage surfaces before selecting persistence; do not serialize process-local `BlockState` IDs.
- Breaking: no.
- Verification: unit tests cover core algorithms and operations; later restart-persistence test only if/when settings are implemented.

### A-11 — Repeated preview work and duplicated geometry — Optional

Elevation and Painter rebuild a circle of columns and issue a client surface-height query each render; their cell geometry is separate, and selection has a third renderer. This is adequate for radius 32 but duplicates mapping and color/depth rules.

- Affected: `render_level_stage`, possible `core::preview`.
- Recommendation: share coordinate/preview data after the next brush design, not as a premature general renderer.
- Breaking: no.
- Verification: pure geometry tests and frame profiling later.

### A-12 — Preview and clicks used camera-center targeting — Important (source-confirmed; runtime outcome pending)

Both tool previews and mouse handlers used `ClientHost::view_hit()`, which is the block along the camera view ray and accepts no cursor coordinates. The custom editor frees the pointer. Screen hooks expose the current pointer in logical GUI pixels, so moving the pointer did not move the preview target. A world click used the same center ray; when that ray missed, the event was canceled but no tool operation was queued.

- Affected: `src/lib.rs::render_level_stage`, `screen_render_post`, and `screen_mouse_button_pressed_pre`.
- SDK evidence: `ScreenView.mouse` / `ClientHost::cursor`, `ScreenView.rect`, `Camera` orientation/FOV, `window_resize` GUI dimensions, and client `LevelRef::clip` are documented in the pinned SDK.
- Resolution: added pure `core::cursor_ray`; preview, Target Info and world clicks now resolve a cursor ray against the loaded client level. UI panels still capture their own clicks; LMB/RMB tool semantics and MMB camera-look semantics remain unchanged.
- Root-cause limit: source proves the coordinate mismatch and silent no-target path. Whether the hook fired on the user's exact failed click remains unknown without a game run.
- Breaking: world targeting changes from the view center to the actual cursor as requested; the custom ray is bounded by the extracted camera far distance and cannot reach unloaded client columns.
- Verification: pure ray tests and Rust checks; manual in-game verification required.

## Horizon SDK findings

- `surface_heights` returns one above the highest block counted by the heightmap; unloaded columns return `None`.
- `read_columns` reads a vertical band around that height, bottom first. With `(1, 1)`, `blocks[index * 2]` is the top counted block at `height - 1`, and the second state is at `height`.
- `LevelRef::block_state` reads an individual loaded position. No arbitrary full-region block read was found in the pinned API.
- `edit_blocks` writes typed block states in bulk, skips unloaded/out-of-height positions, returns the number changed, and does not perform neighbor updates or drops. The mod must decide how to handle a partial count before committing history.
- The pinned SDK exposes biome lookup/set/fill APIs, but no current editor feature calls them.
- The mod declares only the `registries` capability. This audit found no project use of persistent settings or saved per-player history.

## Stabilization changes

- Added `core::surface_top_block_y` for the heightmap first-free-Y convention. Painter uses it consistently for the changed block, its history record, and preview placement.
- Centralized cancellation of queued Elevation, Fill, Painter, and history requests. Explicit close, implicit close, and client-side startup failure paths also clear movement and panel-resize capture.
- Captured middle-button release to match the existing middle-button look drag.
- Bounded all falloff results to the brush radius and added focused tests for radius edges, zero radius, and invalid values.
- Added `core::operation` and `HorizonOperationWorld`; Fill, Painter, and Elevation now share planning, validation, execution, rollback, and history registration.
- Extended bounded history to store whole operations with original, expected, and replacement states. New edits invalidate Redo, and oversized operations are rejected before writing.
- Corrected the history panel label to include Fill, Painter, and Elevation.
- Added `docs/BEHAVIOR_RESEARCH.md` so later tasks can distinguish source facts, game observations, historical reports, and open questions.
- Added a cursor-ray targeting helper shared by mouse clicks, previews and Target Info; documented the source-confirmed cause and runtime uncertainties in `docs/INPUT_PREVIEW_INVESTIGATION.md`.

## Verification

- `cargo fmt` — passed.
- `cargo check` — passed against the repository's pinned local Horizon SDK and native mod manifest.
- `cargo test` — passed: 36 unit tests, 0 failures; no doctests are defined.
- `git diff --check` — passed after the final documentation update.
- The Horizon launcher and game were not started, so no in-game behavior is claimed as validated.

## Prioritized stabilization sequence

1. **Done:** Fix Painter's surface Y mapping and add regression tests. (No API break; `src/lib.rs`, `src/core/surface.rs`.)
2. **Done for editor close/startup failure:** Clear pending operations and input capture. (No API break; `src/lib.rs`; verified by source review.)
3. **Done:** Bound falloff outside the brush and add core tests. (Behavior correction; `src/core/brush.rs`.)
4. **Partially done:** Correct inaccurate history labels; tool completion status and other static placeholders still need follow-up. (No API break; `src/ui.rs`, docs.)
5. **Done:** Define the shared operation representation, connect Fill/Painter/Elevation to history, and cover partial-write rollback. (Internal; `core::operation`, `core::history`, hooks; unit tests.)
6. **Done:** Add reusable pure Brush Engine and bounded multi-region SelectionSet foundations. Existing world tools remain unchanged; integration is a later task.

### Task 003 verification

- `cargo fmt` — passed.
- `cargo check` — passed against the pinned local Horizon SDK.
- `cargo test` — passed: 36 unit tests, 0 failures; no doctests are defined.
- `git diff --check` — run after final documentation updates.
- No game or launcher was started.

No in-game validation is claimed. The master plan and behavior log are separate references; neither grants permission to copy Axiom code, assets or implementation details.
