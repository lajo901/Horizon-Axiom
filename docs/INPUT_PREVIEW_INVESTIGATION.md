# Input, Raycast and Preview Investigation

Date: 2026-12-18. Source and the pinned local Horizon SDK were inspected. The game and launcher were not started.

## Findings

### Preview followed the camera ray, not the cursor

- **Source-confirmed:** `src/lib.rs::render_level_stage` used `ClientHost::view_hit()` for both Elevation and Painter. This API returns the first block along the view/camera ray. It does not take a screen coordinate.
- **Source-confirmed:** the editor screen frees the pointer. `ScreenView.mouse` and `ClientHost::cursor()` expose the live cursor in logical GUI pixels, while camera movement is only updated from middle-button drag. Hover movement does not rotate the camera.
- **Root cause:** the preview footprint was centered on the camera's center ray. Moving the free GUI pointer could not move it.
- **Minimal correction:** convert GUI cursor coordinates to a normalized camera ray using the current camera yaw/pitch/FOV and GUI viewport dimensions, then clip that ray against the client level. Preview, Target Info and click handling now use the same block target.
- **Regression risk:** the new path clips the currently loaded client level and does not raycast distant terrain. GUI scaling, extreme FOV and unusual camera projection behavior need the manual checks below.
- **Game test required:** yes.

### Clicks could be swallowed without queueing an operation

- **Source-confirmed:** `screen_mouse_button_pressed_pre` handles clicks only while `host.mod_screen() == Some(MOD_ID)`. It captures resize controls and UI panels; world clicks then call `view_hit()`. Elevation queues LMB/RMB only when that returns a hit; Painter queues LMB only when it returns a hit and a placeable main-hand block is available; Selection updates its first/second corner only when it returns a hit. The hook cancels the screen event even when no target is returned.
- **SDK-confirmed:** the pinned SDK documents the screen hook as firing before the active screen handles a real mouse press. Button numbers are GLFW: 0 left, 1 right, 2 middle. `ScreenView.mouse` is the GUI-space pointer coordinate. The SDK does not tell a mod whether the screen later handled the click.
- **Root cause:** clicks were resolved against the camera ray, not the pointer ray. On a camera-ray miss, the handler intentionally cancels the UI event and queues no edit, so the press appears to do nothing.
- **Minimal correction:** resolve the same cursor ray used by preview at the event's `screen.mouse` and `screen.rect`; the resulting hit feeds the existing tool queue/selection code. Missing or invalid rays still queue nothing and do not reach gameplay.
- **Inference:** this mismatch explains the reported behavior when the cursor target differs from the center ray or the center ray misses. Whether the game dispatched the hook for the user's specific click is not provable without runtime instrumentation.
- **Game test required:** yes.

## Input-to-operation path

1. `screen_mouse_button_pressed_pre` receives presses while the custom mod screen is open.
2. LMB first checks resize dividers, then right-dock actions, then the left tool grid. Clicks inside either panel are canceled as UI input.
3. On the world viewport, LMB/RMB resolves the cursor ray. Selection stores a hit block as its first or second corner. Elevation queues a hit and button (RMB selects Lower). Painter queues only LMB, and only when the main hand has a placeable block.
4. MMB never queues a world edit. While held, `screen_mouse_dragged_pre` changes the detached camera yaw/pitch; its release is captured.
5. On the next `client_tick_post`, pending Elevation/Painter actions are converted to chat commands. `player_command` checks the server-tracked editor session and dimension, validates and plans the world operation, executes via Horizon `edit_blocks`, then registers history.
6. If there is no hit, or the active tool does not accept that button, no operation is queued. Closing the editor cancels work not yet sent.

## Coordinate and preview path

- **Before correction:** `view_hit()` drove preview, Target Info and tool clicks. It was a camera-center target, cached as the game's latest view hit; there was no screen-to-world conversion.
- **After correction:** GUI pointer pixels are localized to the mod screen rectangle. Width/height come from `ScreenView.rect`, cached while rendering the screen and refreshed by `window_resize` (`gui_width/gui_height`). Camera position, yaw, pitch, vertical FOV and far distance come from `ClientHost::camera()`.
- **Ray convention:** block coordinates are not used until the ray is clipped. GUI top-left is `(0,0)`, right/down positive. Cursor coordinates map to NDC `x=2*x/width-1`, `y=1-2*y/height`. Camera yaw 0 points +Z, positive yaw turns toward -X; negative pitch looks up. The ray is normalized.
- **Hit source:** `host.level(camera.dimension)` followed by `LevelRef::clip(..., ClipBlock::Outline, ClipFluid::None)`. `None`, a miss, world border, invalid camera, invalid viewport, and pointer outside the viewport yield no target.
- **Preview rendering:** `render_level_stage(AfterLevel)` samples loaded surface heights around the common pointer block and draws depth-tested world quads/lines. `screen_render_post` uses the same ray for Target Info. Preview is suppressed while the cursor is over either dock.
- **Camera:** `camera_pose` supplies the detached editor camera. The ray uses the latest extracted `Camera` snapshot. MMB drag changes the stored camera angles; the next extracted frame supplies them to the targeting helper.

## SDK evidence and limits

- **SDK-confirmed:** `ScreenView.mouse` and `ClientHost::cursor()` use logical GUI pixels; `ScreenView.rect` describes the screen frame in those coordinates. `gui_scale()` is the applied logical scale; the mod does not multiply GUI coordinates by it again.
- **SDK-confirmed:** `Camera` exposes position, yaw, pitch, vertical FOV and far clip. `LevelRef::clip` accepts world-space endpoints and collider/outline shape selection, but its docs state that unloaded columns, invalid rays, dynamic shapes and traversal limits can yield `None`. It does not load chunks and offers no cursor-specific built-in ray.
- **SDK-confirmed:** `crosshair_target()` is the game's ordinary block/entity pick using its targeting ray, not a cursor ray. `view_hit()` is the block along the camera view ray. Neither takes GUI coordinates.
- **Unknown:** exact vanilla pick reach/occlusion parity for the custom cursor ray, behavior under shader/camera projection modifications, and runtime hook dispatch for the reported failed clicks.

## Button behavior

| Button | Screen hook path | Current editor behavior |
| --- | --- | --- |
| LMB | `screen_mouse_button_pressed_pre` (GLFW 0), then matching release hook | UI/resizing first; Selection first corner, Elevation raise/current mode, Painter paint if a held block is valid; all screen presses are captured. |
| RMB | `screen_mouse_button_pressed_pre` (GLFW 1), then matching release hook | Selection second corner or Elevation Lower. Painter and other tools do not queue edits. Captured by the mod screen. |
| MMB | `screen_mouse_button_pressed_pre` (GLFW 2), drag, release | No world edit. Drag rotates the detached camera; press/release are captured. |

## Remaining uncertainties and manual test

Source confirms the coordinate-source defect and the no-target silent path. It does not prove the revised ray matches all runtime camera matrices or that every user's input reaches this hook. After installing the build, test in a loaded world:

1. Open the editor and select Painter. Move the free pointer between two visible columns without pressing; the preview and Target Info should move to those columns.
2. Move the pointer onto a dock; the preview should disappear there, and clicking controls should affect only the UI.
3. With a placeable block in the main hand, LMB different world positions; Painter should edit around each pointer target. Try with an empty hand and confirm no edit.
4. Select Elevation. LMB should use the selected mode; RMB should lower at the cursor target.
5. Select Selection. LMB/RMB should set the two corners at cursor targets.
6. MMB-drag should rotate the camera; its pointer ray and preview should follow the new view. MMB alone should not edit.
7. Repeat at another GUI scale, after resizing the window, with a pointer at each viewport edge, with the ray aimed at sky, and where the target column is unloaded.

Record whether the screen hook fires, whether the cursor ray returns a block, and whether the server command is sent for any remaining failure. Do not treat an absent/unloaded ray target as a successful edit.

## Follow-up input fixes

- The horizontal camera basis now points opposite the previous basis. The old ray put the world point on the opposite side of the camera center when the free pointer moved horizontally; the center ray was unaffected. The regression assertion now expects a pointer right of center to steer the ray left in world X for yaw 0.
- WASD, Space, left Shift and left Control now track physical key press/repeat/release through the SDK's window `input_key` hook. This avoids relying on key events dispatched only to the open screen.
- Right Shift requests editor close through the same hook. `client_tick_post` performs the camera return and closes the screen; Escape is canceled while the editor is open.
- Selection draws a temporary box from its first corner to the current pointer hit before the second click. LMB sets the first corner; RMB fixes the opposite corner. Enter or keypad Enter confirms it, and Backspace cancels the selection. F submits Fill only for a confirmed selection.
- `client_tick_post` now processes the open editor before checking `ClientHost::playing()`. Horizon defines `playing()` as gameplay with nothing over the world; the prior early return prevented camera movement, close requests and queued edits from running under the mod screen.
- Both side panels clip and scroll their content independently. Their minimum width is 132 GUI pixels. The pinned SDK exposes no 2D text scale and no cursor-shape request on `DrawContext`; a small `↔` indicator is drawn over resize dividers, but the native cursor itself cannot change with this SDK.

## Current mouse controls

- Selection uses only LMB: first click sets corner one, second sets corner two, and third begins a new selection. Enter confirms; Enter again clears; Backspace cancels.
- RMB drag rotates the camera. It does not set selection corners or trigger Elevation edits. Elevation uses LMB with the selected mode, including Lower. MMB is unused.
