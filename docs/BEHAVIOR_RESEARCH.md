# Behavior Research

This log records behavior established from the Rust source and the pinned Horizon SDK. It separates source-confirmed behavior from gameplay observation. The current source has not been tested in a running game; the user handles game testing.

## Evidence labels

- **Source-confirmed** — directly verified in the current Rust implementation or pinned SDK.
- **Game-observed** — verified by an actual in-game run of the current revision.
- **Historical report** — reported by the user or seen in an earlier revision; not rechecked against the current source.
- **Unknown** — needs an authorized future test or implementation.

## Editor session and camera

- **Source-confirmed:** Right Shift and M open the editor. Escape follows Horizon's normal screen-close path. Closing returns the player to the observer camera position through a server command.
- **Source-confirmed:** While the editor is open, WASD moves the observer camera, Space/Shift move vertically, Ctrl increases movement speed, and middle-button drag changes yaw and pitch.
- **Source-confirmed:** The two side docks capture mouse input. Their left-button dividers resize them. UI clicks do not reach the active tool.
- **Source-confirmed:** Closing the editor discards queued, unsent edits and history requests, clears movement keys, and ends a panel resize drag. Edits already sent to the server are not rolled back by closing.
- **Source-confirmed:** If the editor screen cannot open or the client cannot send the session-open command, startup clears the saved camera and pending input state. A server-side session rejection has no acknowledgement path yet.
- **Game-observed:** No current-revision game observation is recorded.
- **Unknown:** Behavior if the server rejects the session-open request after the client successfully queues it, or if the client disconnects during a pending operation.

## Selection

- **Source-confirmed:** Selection is the default two-corner inclusive cuboid. LMB sets/replaces the first corner and clears the second; RMB sets the second corner. Bounds normalize either corner order. A wireframe cuboid shows the selected volume.
- **Source-confirmed:** Selection remains stored when changing tools; the outline is rendered whenever a completed selection exists, not only while Selection is active.
- **Source-confirmed:** F fills a completed selection with the default block state of the main-hand item. Fill is bounded to 1,048,576 blocks and 65,536 columns, validates dimension and loaded blocks, and is recorded in bounded undo/redo history.
- **Source-confirmed:** Ctrl+Z and Ctrl+Y request Undo and Redo while the editor is open. Conflicts leave history intact if a target block no longer has the expected state.
- **Mouse lifecycle:** Both selection corners are recorded on button press. Release performs no selection action and is captured. There is no drag selection, selection-clear shortcut, add/subtract/intersect mode, or selection mask.
- **Preview:** The preview is an axis-aligned cuboid outline at block boundaries. Fill has no separate per-block change preview.
- **Cancel:** Closing clears queued, unsent Fill requests. It does not clear the selection or undo already applied edits.
- **Edge cases:** Fill has no game-independent region reader in the pinned SDK and scans individual block positions before its bulk write. The maximum-size scan may be expensive. Unloaded or unavailable blocks reject the operation.
- **Game-observed:** No current-revision game observation is recorded.

## Elevation

- **Source-confirmed:** Radius is configurable from 1 to 32 blocks. Modes are Raise, Lower, Flatten, Flatten Up, and Flatten Down. LMB uses the selected mode; RMB always uses Lower.
- **Source-confirmed:** Each press queues one edit. On the next client tick, it is sent to the server. The clicked block and button are captured on press; the current radius and selected mode are read when the queue drains. The server reads loaded surface columns and writes at most one surface block per affected column. The operation uses strength 1 and Smooth falloff, so this is not a continuous stroke and currently has no configurable strength or falloff.
- **Source-confirmed:** The target height comes from the block under the crosshair plus one. Flatten variants move toward that target. Elevation is not included in Undo/Redo history.
- **Preview:** While Elevation is active, the preview samples the circular horizontal footprint against client surface heights. It draws only cells where the selected mode predicts a height change; colors vary by mode. Preview and edits are limited to loaded columns.
- **Mouse lifecycle:** Press applies/queues the action; release is captured and does not repeat or extend it. There is no interpolation between pointer positions.
- **Cancel:** Closing before the next tick discards a queued Elevation edit. After its command is sent, closing does not undo it.
- **Edge cases:** Brush radius is 1–32. Unloaded columns are skipped. The server currently does not check X/Z brush-offset overflow or world-coordinate limits before building the column list. No continuous-stroke grouping or history exists.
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

1. Audit shared Brush Engine and Selection requirements against this log and the architecture report.
2. Build the reusable Brush Engine and finish Selection fundamentals without breaking Fill.
3. Complete Elevation modes, continuous application, configurable falloff and smoothing, preview, cancellation, and history.
4. Add the other tools only after recording their behavior and shared requirements.
