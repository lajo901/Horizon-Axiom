# Behavior Research

This log records behavior established from the Rust source and the pinned Horizon SDK. It separates source-confirmed behavior from gameplay observation. The current source has not been tested in a running game; the user handles game testing.

## Evidence labels

- **Source-confirmed** — directly verified in the current Rust implementation or pinned SDK.
- **Game-observed** — verified by an actual in-game run of the current revision.
- **Historical report** — reported by the user or seen in an earlier revision; not rechecked against the current source.
- **Unknown** — needs an authorized future test or implementation.

## Editor session and camera

- **Source-confirmed:** Right Shift opens or closes the editor. Escape follows Horizon's normal screen-close path. Closing returns the player to the observer camera position through a server command. M is not registered.
- **Source-confirmed:** While the editor is open, WASD moves the observer camera, Space/Shift move vertically, Ctrl increases movement speed, and right-button drag changes yaw and pitch.
- **Source-confirmed:** The two side docks capture mouse input. Their left-button dividers resize them. UI clicks do not reach the active tool.
- **Source-confirmed:** Closing the editor discards queued, unsent edits and history requests, clears movement keys, and ends a panel resize drag. Edits already sent to the server are not rolled back by closing.
- **Source-confirmed:** If the editor screen cannot open or the client cannot send the session-open command, startup clears the saved camera and pending input state. A server-side session rejection has no acknowledgement path yet.
- **Game-observed:** No current-revision game observation is recorded.
- **Unknown:** Behavior if the server rejects the session-open request after the client successfully queues it, or if the client disconnects during a pending operation.
- **Historical game observation (user-reported; exact build/tool not identified):** The active tool preview did not follow the cursor and mouse presses did not trigger it. Task 004 corrected the source-confirmed camera-ray/cursor-ray mismatch; current-game behavior has not been rechecked.

## Selection

- **Source-confirmed:** Selection is the default two-corner inclusive cuboid. The first LMB sets corner one, the second LMB sets corner two, and the third LMB starts a new selection. Bounds normalize either corner order. A wireframe cuboid shows the selected volume.
- **Source-confirmed:** Selection remains stored when changing tools; the outline is rendered whenever a completed selection exists, not only while Selection is active.
- **Source-confirmed:** F fills a completed selection with the default block state of the main-hand item. Fill is bounded to 1,048,576 blocks and 65,536 columns, validates dimension, bounds, and loaded blocks, and is recorded in bounded undo/redo history.
- **Source-confirmed:** Ctrl+Z and Ctrl+Y request Undo and Redo while the editor is open. Conflicts leave history intact if a target block no longer has the expected state.
- **Mouse lifecycle:** Both selection corners are recorded on LMB press. RMB is reserved for camera look. Release performs no selection action and is captured. There is no drag selection, add/subtract/intersect mode, or selection mask.
- **Preview:** The preview is an axis-aligned cuboid outline at block boundaries. Fill has no separate per-block change preview.
- **Cancel:** Closing clears queued, unsent Fill requests. It does not clear the selection or undo already applied edits.
- **Edge cases:** Fill has no game-independent region reader in the pinned SDK and scans individual block positions before its bulk write. The maximum-size scan may be expensive. Unloaded or unavailable blocks reject the operation.
- **Game-observed:** No current-revision game observation is recorded.

## Elevation

- **Source-confirmed:** Radius is configurable from 1 to 32 blocks. Modes are Raise, Lower, Flatten, Flatten Up, and Flatten Down. LMB uses the selected mode; RMB is reserved for camera look.
- **Source-confirmed:** Each LMB press queues one edit. On the next client tick, it is sent to the server. The clicked block is captured on press; the current radius and selected mode are read when the queue drains. The server reads loaded surface columns and writes at most one surface block per affected column. The operation uses strength 1 and Smooth falloff, so this is not a continuous stroke and currently has no configurable strength or falloff.
- **Source-confirmed:** The target height comes from the block under the cursor ray plus one. Flatten variants move toward that target. Elevation operations are now included in the same bounded Undo/Redo history as Fill and Painter.
- **Preview:** While Elevation is active, the preview samples the circular horizontal footprint against client surface heights. It draws only cells where the selected mode predicts a height change; colors vary by mode. Preview and edits are limited to loaded columns.
- **Mouse lifecycle:** Press applies/queues the action; release is captured and does not repeat or extend it. There is no interpolation between pointer positions.
- **Cancel:** Closing before the next tick discards a queued Elevation edit. After its command is sent, closing does not undo it.
- **Edge cases:** Brush radius is 1–32. Unloaded columns are skipped by the surface read; planned block states are then checked against world/build-height bounds and loaded block reads before execution. The validated center range and small radius keep X/Z offset arithmetic within `i32`. No continuous-stroke grouping exists.
- **Game-observed:** No current-revision game observation is recorded.

## Painter

- **Source-confirmed:** Radius is configurable from 1 to 32 blocks. LMB captures the dimension, center, and default block state of the main-hand item, then queues a circular horizontal footprint. The current radius is read when the queue drains. It paints the top counted surface block in each loaded column. Painter edits are recorded in the same bounded history as Fill.
- **Source-confirmed:** The heightmap gives the first free Y. The top surface block is at `first_free_y - 1`; the implementation and preview use this mapping. The preview outlines the top face of the block to be painted.
- **Mouse lifecycle:** One LMB press queues one operation. Release does not extend the operation. There is no drag stroke.
- **Cancel:** Closing before the next client tick discards the queued Painter operation. Closing after it is sent does not undo it; use Undo while a valid editor session is open.
- **Edge cases:** The operation skips unloaded columns and ignores columns whose surface state already matches the chosen block. No block state is selected if the main-hand stack has no placeable block. X/Z brush-offset overflow is not explicitly validated.
- **Game-observed:** No current-revision game observation is recorded.

## Shared brush calculations

- **Source-confirmed:** `BrushShape` supports sphere, cube, and cylinder membership on integer offsets. Current Painter and Elevation generate a horizontal circle directly and do not call `BrushShape::contains`.
- **Source-confirmed:** Falloff supports Constant, Linear, and Smooth weights. All return zero outside radius; at zero radius, only the center has weight 1. Elevation currently hardcodes Smooth.
- **Unknown:** Brush orientation, inner radius, masks, continuous strokes, volumetric operation, and brush-shape selection are not implemented.

## Input targeting and previews

- **Source-confirmed:** The custom editor screen is checked by `host.mod_screen()`. Its press hook reads `ScreenView.mouse` and `ScreenView.rect` in GUI pixels; panel hits and resize dividers consume clicks. Screen hooks use GLFW numbering: LMB 0, RMB 1, MMB 2.
- **Source-confirmed:** Before Task 004, preview, Target Info and tool clicks called `view_hit()`, the camera-view block hit that takes no pointer coordinate. The detached camera and free GUI cursor are independent; consequently preview followed the view center.
- **SDK-confirmed:** `ClientHost::cursor()` uses the same logical GUI pixels; `ScreenView.rect` supplies the GUI viewport. `Camera` supplies position/yaw/pitch/FOV/far distance. `LevelRef::clip` accepts a world-space ray and outline/collider choice, does not load chunks, and may return `None` for unloaded columns or invalid/traversal-limited rays.
- **Source-confirmed:** Current code builds a normalized ray from cursor position and camera yaw/pitch/FOV, then calls client `LevelRef::clip` with outline blocks and no fluids. Preview, Target Info and LMB tool actions share this target calculation. Preview is suppressed over the editor docks.
- **Source-confirmed:** LMB queues a Selection corner, the current Elevation mode, or Painter when a held placeable block exists. RMB drag changes camera orientation and never queues an edit. MMB is captured and unused. A no-hit click is canceled by the editor screen but queues no operation.
- **Inference:** The previous pointer/view-ray mismatch explains the reported preview offset and clicks appearing inert when the center ray missed or diverged from the pointer. The source does not prove that the screen hook fired for the user's particular runtime press.
- **Unknown / game test required:** Cursor-ray parity across GUI scales, modified FOV/shaders, camera changes and edge coordinates; user confirmation that Painter/Elevation/Selection now respond in-game.

### Selection confirmation and editor input lifecycle

- **SDK-confirmed:** `ClientHost::playing()` means gameplay with nothing over the world. A client mod screen is an overlay and must be serviced before using that gate.
- **Source-confirmed:** Editor input, queued Fill, camera movement and Right Shift close requests are processed by `client_tick_post`. The editor screen now takes priority over the `playing()` early return, which previously prevented those queues from draining while the overlay was open.
- **Source-confirmed:** Escape remains captured so Right Shift is the close control. Right Shift is captured by the screen key hook and the next client tick closes the screen and returns the player to the editor camera position.
- **Source-confirmed:** Movement key press/release events are tracked while the editor screen is open; the detached camera advances on subsequent client ticks.
- **Source-confirmed:** Selection corners are set by consecutive LMB presses; the third press starts over. Enter or keypad Enter confirms it. Pressing Enter again clears the active selection. Backspace cancels and clears it without editing blocks. F queues Fill only for a confirmed selection, then the client tick sends the command to the server.
- **Source-confirmed:** Repeating Enter while a selection is confirmed clears it. Fill uses the main-hand block's default state when available; an empty/non-block hand falls back to `minecraft:air`.
- **Source-confirmed:** Camera strafe uses the screen-right basis: at yaw 0, D moves toward negative X and A toward positive X. RMB drag rotates the camera; MMB is unused.
- **Source-confirmed:** Vertical camera look is inverted relative to the prior implementation: dragging RMB upward increases pitch and dragging downward decreases it. Elevation dropdown clicks are accepted only inside the dropdown control and its popup bounds.
- **SDK limitation:** The pinned client API can open/close a mod screen or close the current screen, but cannot open the vanilla pause screen over a mod screen. Escape remains captured to preserve the editor and Right Shift toggle until Horizon exposes a screen-stack/open-pause API.

## Brush Engine and SelectionSet

- **Source-confirmed:** `BrushConfig` samples integer block positions at their centers in world coordinates, transforms to local coordinates by inverse yaw/pitch/roll, and evaluates Sphere/Cube/Cylinder boundaries with independent axis radii. Two-dimensional sampling ignores local Y; three-dimensional sampling uses it.
- **Source-confirmed:** Configuration rejects non-finite inputs, negative/zero active radii, strength outside 0..=1 and inner radius outside 0..=1. Inner radius is a fraction of the normalized outer boundary. Constant falloff is full only through the inner region, then drops to zero; Linear and Smooth fade to zero at the outer boundary.
- **Source-confirmed:** Enumeration is sorted x/y/z, unique by construction and rejects bounding boxes that exceed the configured sample cap or integer coordinates. Stroke interpolation spacing is no greater than half the smallest active radius or 0.25 blocks, whichever is smaller; overlaps combine using maximum weight. Stroke centers are an immutable configuration snapshot and cancellation discards them.
- **Source-confirmed:** `SelectionSet` uses disjoint cuboid regions and avoids eagerly storing block positions. Replace/Add/Subtract/Intersect are exact; Add subtracts existing regions from incoming regions. Iteration is lazy and deterministic. Adjacent regions remain separate. Limits are 256 regions and 1,048,576 blocks; transforms use checked coordinates. `ExplicitBlockSet` supports sparse selections with sorted unique coordinates and the same maximum block count.
- **Source-confirmed:** Existing Painter, Elevation, Fill, current UI selection, and history do not yet consume the new BrushConfig/BrushStroke or `SelectionSet`; their algorithms are unchanged. Cursor targeting is a separate input correction.
- **Unknown:** The new pure engine has no game-observed integration, preview, or brush UI. Selection UI boolean controls are not implemented.

## Shared edit operations and history

- **Source-confirmed:** Fill Selection, Painter, and Elevation now create labeled operations scoped to a dimension. Each block change stores its original state, expected current state, and replacement state. The history map is additionally scoped by player ID and cleared when that player logs out.
- **Source-confirmed:** Planning is separate from validation and execution. Plan construction rejects empty operations and duplicate coordinates. Validation checks world/build-height bounds, reads loaded block states and removes no-op changes. Execution converts the operation to Horizon `BlockEdit` runs.
- **Source-confirmed:** Undo and Redo compare every current block against the operation's expected state before writing. Conflicts and unloaded blocks leave the history entry available. A successfully recorded new operation clears Redo.
- **Source-confirmed:** History is in-memory and bounded to 32 operations and 1,048,576 block changes per player/dimension. Entries above the change limit are rejected explicitly before world writes. Process-local Horizon `BlockState` values are not serialized.
- **Source-confirmed:** Horizon `edit_blocks` returns the count of blocks changed. Unloaded chunks and out-of-height run portions are skipped; documented `Err` cases change nothing. If the returned count differs, the executor reads back affected positions, attempts to restore only positions still at the operation's replacement state, and records only any residual changes confirmed still applied.
- **Unknown:** `edit_blocks` does not promise atomicity or identify which positions changed. A world changing concurrently between readback and rollback cannot be made fully race-free through this API; incomplete rollback is reported and verified residual changes stay undoable.
- **Game-observed:** No current-revision game observation is recorded.

## Earlier visual report

- **Historical report:** The user previously reported a brush preview grid that was misaligned with world axes and did not represent the actual edited blocks. That report predates the current source audit; it has not been verified or dismissed for the current revision.

## Future research template

### [Feature or tool]

- **Source-confirmed:**
- **Game-observed:**
- **Parameters:**
- **Key bindings:**
- **Preview:**
- **Mouse press / move / release:**
- **Cancel:**
- **Edge cases:**
- **Tests still needed:**
- **Unknown:**

## Next research and implementation order

1. Verify Task 004's cursor-follow and click routing in the current game build; report any remaining failure with hook/target/dispatch observations.
2. Integrate the Brush Engine into Painter or Elevation with behavior-preserving tests and single-operation stroke history.
3. Add UI controls for SelectionSet operations, then complete Elevation modes, configurable falloff, smoothing, preview and continuous strokes.
4. Add more tools only after recording their behavior and shared requirements.
