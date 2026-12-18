pub mod core;
mod ui;

use mod_api::{
    self, BlockEdit, BlockRun, CameraPoseEvent, ClientHost, ClientTickPostEvent, Hand, Heightmap,
    Hooks, KeyConflictContext, KeyRegistration, MouseButtonPreEvent, PlayerCommandEvent,
    PlayerLoggedOutEvent, Registrar, RegistrationContext, RenderLevelStage, RenderLevelStageEvent,
    ScreenKeyPressedPreEvent, ScreenKeyReleasedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenRenderPostEvent, ServerHost, Text, WorldDepth, WorldLine, WorldQuad,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};

const MOD_ID: &str = "axiom_horizon";
const OPEN_EDITOR: &str = "open_editor";
const OPEN_EDITOR_RIGHT_SHIFT: &str = "open_editor_right_shift";

struct Mod {
    editor: Mutex<core::EditorState>,
    radius: Mutex<u32>,
    elevation_mode: Mutex<core::ElevationMode>,
    camera: Mutex<Option<EditorCamera>>,
    sessions: Mutex<HashSet<u128>>,
    movement_keys: Mutex<HashSet<&'static str>>,
    pending_edits: Mutex<Vec<PendingElevation>>,
    pending_fills: Mutex<Vec<PendingFill>>,
    pending_paints: Mutex<Vec<PendingPaint>>,
    pending_history: Mutex<Vec<HistoryAction>>,
    histories: Mutex<HashMap<(u128, String), core::EditHistory<mod_api::BlockState>>>,
    panel_widths: Mutex<Option<(f32, f32)>>,
    resize_drag: Mutex<Option<bool>>,
    panel_state: Mutex<ui::PanelState>,
}

#[derive(Clone, Copy)]
struct EditorCamera {
    position: [f64; 3],
    eye_height: f32,
    yaw: f32,
    pitch: f32,
}

#[derive(Clone, Copy)]
struct PendingElevation {
    button: i32,
    block: [i32; 3],
}

#[derive(Clone)]
struct PendingFill {
    dimension: String,
    bounds: core::SelectionBounds,
    block_state: String,
}

#[derive(Clone)]
struct PendingPaint {
    dimension: String,
    center: [i32; 2],
    block_state: String,
}

#[derive(Clone, Copy)]
enum HistoryAction {
    Undo,
    Redo,
}

impl Default for Mod {
    fn default() -> Self {
        Self {
            editor: Mutex::default(),
            radius: Mutex::new(4),
            elevation_mode: Mutex::new(core::ElevationMode::Raise),
            camera: Mutex::new(None),
            sessions: Mutex::new(HashSet::new()),
            movement_keys: Mutex::new(HashSet::new()),
            pending_edits: Mutex::new(Vec::new()),
            pending_fills: Mutex::new(Vec::new()),
            pending_paints: Mutex::new(Vec::new()),
            pending_history: Mutex::new(Vec::new()),
            histories: Mutex::new(HashMap::new()),
            panel_widths: Mutex::new(None),
            resize_drag: Mutex::new(None),
            panel_state: Mutex::new(ui::PanelState::default()),
        }
    }
}

impl Mod {
    fn cancel_pending_work(&self) {
        self.pending_edits
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
        self.pending_fills
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
        self.pending_paints
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
        self.pending_history
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
        self.movement_keys
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
        *self.resize_drag.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        registrar.register_key_mapping(
            KeyRegistration::new(OPEN_EDITOR, "key.keyboard.right.shift")
                .label("key.axiom_horizon.open_editor")
                .context(KeyConflictContext::InGame),
        );
        registrar.register_key_mapping(
            KeyRegistration::new(OPEN_EDITOR_RIGHT_SHIFT, "key.keyboard.m")
                .label("key.axiom_horizon.open_editor_alt")
                .context(KeyConflictContext::InGame),
        );
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() {
            return;
        }
        let right_shift = host.consume_click(MOD_ID, OPEN_EDITOR);
        let m_key = host.consume_click(MOD_ID, OPEN_EDITOR_RIGHT_SHIFT);
        if host.mod_screen() == Some(MOD_ID) {
            if right_shift || m_key {
                self.cancel_pending_work();
                let camera = self.camera.lock().unwrap_or_else(|p| p.into_inner()).take();
                host.mod_screen_close(MOD_ID);
                if let Some(camera) = camera {
                    let dimension = host
                        .camera()
                        .map(|c| c.dimension)
                        .unwrap_or_else(|| "minecraft:overworld".into());
                    let _ = host.send_chat(&format!(
                        "/axiom_horizon_return {:.3} {:.3} {:.3} {:.3} {:.3} {dimension}",
                        camera.position[0],
                        camera.position[1] - f64::from(camera.eye_height),
                        camera.position[2],
                        camera.yaw,
                        camera.pitch
                    ));
                }
            } else if let Some(camera) = self
                .camera
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_mut()
            {
                for pending in self
                    .pending_edits
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .drain(..)
                {
                    let dimension = host
                        .camera()
                        .map(|c| c.dimension)
                        .unwrap_or_else(|| "minecraft:overworld".into());
                    let radius = *self.radius.lock().unwrap_or_else(|p| p.into_inner());
                    let selected_mode = *self
                        .elevation_mode
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    let mode = if pending.button == 1 {
                        core::ElevationMode::Lower
                    } else {
                        selected_mode
                    };
                    let command = format!(
                        "/axiom_horizon_elevate {} {} {} {} {} {}",
                        dimension,
                        pending.block[0],
                        pending.block[2],
                        pending.block[1] + 1,
                        radius,
                        mode.command_name()
                    );
                    if let Err(error) = host.send_chat(&command) {
                        let _ = host
                            .show_action_bar(Text::literal(format!("Elevation failed: {error}")));
                    }
                }
                for action in self
                    .pending_history
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .drain(..)
                {
                    let Some(dimension) = host.camera().map(|camera| camera.dimension) else {
                        continue;
                    };
                    let action = match action {
                        HistoryAction::Undo => "undo",
                        HistoryAction::Redo => "redo",
                    };
                    if let Err(error) =
                        host.send_chat(&format!("/axiom_horizon_history {action} {dimension}"))
                    {
                        let _ = host.show_action_bar(Text::literal(format!(
                            "History action failed: {error}"
                        )));
                    }
                }
                for pending in self
                    .pending_fills
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .drain(..)
                {
                    let bounds = pending.bounds;
                    let command = format!(
                        "/axiom_horizon_fill {} {} {} {} {} {} {} {}",
                        pending.dimension,
                        bounds.min.x,
                        bounds.min.y,
                        bounds.min.z,
                        bounds.max.x,
                        bounds.max.y,
                        bounds.max.z,
                        pending.block_state
                    );
                    if let Err(error) = host.send_chat(&command) {
                        let _ =
                            host.show_action_bar(Text::literal(format!("Fill failed: {error}")));
                    }
                }
                for pending in self
                    .pending_paints
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .drain(..)
                {
                    let radius = *self.radius.lock().unwrap_or_else(|p| p.into_inner());
                    let command = format!(
                        "/axiom_horizon_paint {} {} {} {} {}",
                        pending.dimension,
                        pending.center[0],
                        pending.center[1],
                        radius,
                        pending.block_state
                    );
                    if let Err(error) = host.send_chat(&command) {
                        let _ =
                            host.show_action_bar(Text::literal(format!("Paint failed: {error}")));
                    }
                }
                let movement = self.movement_keys.lock().unwrap_or_else(|p| p.into_inner());
                let yaw = camera.yaw.to_radians();
                let forward = [-(yaw.sin() as f64), yaw.cos() as f64];
                let right = [forward[1], -forward[0]];
                let speed = if movement.contains("key.keyboard.left.control") {
                    0.8
                } else {
                    0.28
                };
                if movement.contains("key.keyboard.w") {
                    camera.position[0] += forward[0] * speed;
                    camera.position[2] += forward[1] * speed;
                }
                if movement.contains("key.keyboard.s") {
                    camera.position[0] -= forward[0] * speed;
                    camera.position[2] -= forward[1] * speed;
                }
                if movement.contains("key.keyboard.d") {
                    camera.position[0] += right[0] * speed;
                    camera.position[2] += right[1] * speed;
                }
                if movement.contains("key.keyboard.a") {
                    camera.position[0] -= right[0] * speed;
                    camera.position[2] -= right[1] * speed;
                }
                if movement.contains("key.keyboard.space") {
                    camera.position[1] += speed;
                }
                if movement.contains("key.keyboard.left.shift") {
                    camera.position[1] -= speed;
                }
                let _ = host.set_local_rotation(camera.yaw, camera.pitch);
            }
            return;
        }
        let camera = self.camera.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(camera) = camera {
            self.cancel_pending_work();
            let dimension = host
                .camera()
                .map(|c| c.dimension)
                .unwrap_or_else(|| "minecraft:overworld".into());
            let _ = host.send_chat(&format!(
                "/axiom_horizon_return {:.3} {:.3} {:.3} {:.3} {:.3} {dimension}",
                camera.position[0],
                camera.position[1] - f64::from(camera.eye_height),
                camera.position[2],
                camera.yaw,
                camera.pitch
            ));
            return;
        }
        if !right_shift && !m_key {
            return;
        }
        if let Some(camera) = host.camera() {
            *self.camera.lock().unwrap_or_else(|p| p.into_inner()) = Some(EditorCamera {
                position: camera.position,
                eye_height: camera.eye_height,
                yaw: camera.yaw,
                pitch: camera.pitch,
            });
        } else {
            return;
        }
        if host.mod_screen_open(MOD_ID) {
            if let Err(error) = host.send_chat("/axiom_horizon_session open") {
                host.mod_screen_close(MOD_ID);
                self.camera.lock().unwrap_or_else(|p| p.into_inner()).take();
                self.cancel_pending_work();
                let _ =
                    host.show_action_bar(Text::literal(format!("Editor session failed: {error}")));
            }
        } else {
            self.camera.lock().unwrap_or_else(|p| p.into_inner()).take();
            self.cancel_pending_work();
        }
    }

    fn mouse_button_pre(
        &self,
        _: &mut dyn ClientHost,
        _: &mut MouseButtonPreEvent,
    ) -> mod_api::Flow {
        mod_api::Flow::Continue
    }

    fn camera_pose(&self, _: &dyn ClientHost, event: &mut CameraPoseEvent<'_>) {
        if let Some(camera) = self
            .camera
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            event.position.copy_from_slice(&camera.position);
            event.yaw = camera.yaw;
            event.pitch = camera.pitch;
        }
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        if host.mod_screen() == Some(MOD_ID)
            && matches!(
                event.key,
                "key.keyboard.w"
                    | "key.keyboard.a"
                    | "key.keyboard.s"
                    | "key.keyboard.d"
                    | "key.keyboard.space"
                    | "key.keyboard.left.shift"
                    | "key.keyboard.left.control"
            )
        {
            if let Some(key) = movement_key(event.key) {
                self.movement_keys
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(key);
            }
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        if host.mod_screen() == Some(MOD_ID)
            && event.modifiers & 2 != 0
            && !event.repeat
            && matches!(event.key, "key.keyboard.z" | "key.keyboard.y")
        {
            self.pending_history
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .push(if event.key == "key.keyboard.z" {
                    HistoryAction::Undo
                } else {
                    HistoryAction::Redo
                });
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        if host.mod_screen() == Some(MOD_ID) && event.key == "key.keyboard.f" && !event.repeat {
            let editor = self.editor.lock().unwrap_or_else(|p| p.into_inner());
            if editor.active_tool != core::ActiveTool::Selection {
                return mod_api::Flow::Continue;
            }
            let bounds = editor.selection();
            drop(editor);
            let Some(bounds) = bounds else {
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            };
            let block_state = host
                .local_held_stack(Hand::Main)
                .and_then(|stack| host.item_block(stack.item()))
                .and_then(|block| host.block_state_default(block))
                .and_then(|state| host.block_state_string(state));
            let Some(block_state) = block_state else {
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            };
            let dimension = host
                .camera()
                .map(|camera| camera.dimension)
                .unwrap_or_else(|| "minecraft:overworld".into());
            self.pending_fills
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .push(PendingFill {
                    dimension,
                    bounds,
                    block_state,
                });
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        mod_api::Flow::Continue
    }

    fn screen_key_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyReleasedPreEvent<'_>,
    ) -> mod_api::Flow {
        if host.mod_screen() == Some(MOD_ID)
            && matches!(
                event.key,
                "key.keyboard.w"
                    | "key.keyboard.a"
                    | "key.keyboard.s"
                    | "key.keyboard.d"
                    | "key.keyboard.space"
                    | "key.keyboard.left.shift"
                    | "key.keyboard.left.control"
            )
        {
            if let Some(key) = movement_key(event.key) {
                self.movement_keys
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(key);
            }
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        mod_api::Flow::Continue
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenMouseDraggedPreEvent<'_>,
    ) -> mod_api::Flow {
        if host.mod_screen() == Some(MOD_ID) && event.button == 0 {
            if let Some(left) = *self.resize_drag.lock().unwrap_or_else(|p| p.into_inner()) {
                let mut widths = self.panel_widths.lock().unwrap_or_else(|p| p.into_inner());
                let size = event.screen.rect[2];
                let (mut l, mut r) = widths.unwrap_or_else(|| ui::panel_widths(size));
                if left {
                    l = (l + event.delta[0]).clamp(150.0, size * 0.38);
                } else {
                    r = (r - event.delta[0]).clamp(150.0, size * 0.38);
                }
                *widths = Some((l, r));
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            }
        }
        if host.mod_screen() == Some(MOD_ID) && event.button == 2 {
            if let Some(camera) = self
                .camera
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_mut()
            {
                camera.yaw -= event.delta[0] * 0.45;
                camera.pitch = (camera.pitch + event.delta[1] * 0.45).clamp(-89.0, 89.0);
            }
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        mod_api::Flow::Continue
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> mod_api::Flow {
        if host.mod_screen() == Some(MOD_ID) {
            if event.button == 0 {
                let was_resizing = self
                    .resize_drag
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .take()
                    .is_some();
                if was_resizing {
                    event.cancelled = true;
                    return mod_api::Flow::Cancel;
                }
            }
            let sizes = *self.panel_widths.lock().unwrap_or_else(|p| p.into_inner());
            if matches!(event.button, 0 | 1) {
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            }
            if event.button == 2 {
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            }
            if ui::panel_contains(event.screen.mouse, event.screen.rect[2], sizes) {
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            }
        }
        mod_api::Flow::Continue
    }

    fn player_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerCommandEvent<'_>,
    ) -> mod_api::Flow {
        if let Some(action) = event.command.strip_prefix("axiom_horizon_session ") {
            event.cancelled = true;
            let mut sessions = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
            match action {
                "open" => {
                    sessions.insert(event.player);
                }
                "close" => {
                    sessions.remove(&event.player);
                }
                _ => event
                    .replies
                    .push(Text::literal("Invalid editor session action")),
            }
            return mod_api::Flow::Cancel;
        }
        if let Some(args) = event.command.strip_prefix("axiom_horizon_return ") {
            event.cancelled = true;
            let mut sessions = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
            if !sessions.contains(&event.player) {
                event
                    .replies
                    .push(Text::literal("No active Axiom Horizon editor session"));
                return mod_api::Flow::Cancel;
            }
            let result = (|| -> Result<bool, String> {
                let mut fields = args.split_whitespace();
                let x: f64 = fields
                    .next()
                    .ok_or("missing x")?
                    .parse()
                    .map_err(|_| "invalid x")?;
                let y: f64 = fields
                    .next()
                    .ok_or("missing y")?
                    .parse()
                    .map_err(|_| "invalid y")?;
                let z: f64 = fields
                    .next()
                    .ok_or("missing z")?
                    .parse()
                    .map_err(|_| "invalid z")?;
                let yaw: f32 = fields
                    .next()
                    .ok_or("missing yaw")?
                    .parse()
                    .map_err(|_| "invalid yaw")?;
                let pitch: f32 = fields
                    .next()
                    .ok_or("missing pitch")?
                    .parse()
                    .map_err(|_| "invalid pitch")?;
                let dimension = fields.next().ok_or("missing dimension")?;
                if fields.next().is_some()
                    || ![x, y, z].into_iter().all(f64::is_finite)
                    || ![yaw, pitch].into_iter().all(f32::is_finite)
                    || !dimension.starts_with("minecraft:")
                    || !dimension.chars().all(|c| {
                        c.is_ascii_lowercase()
                            || c.is_ascii_digit()
                            || c == ':'
                            || c == '_'
                            || c == '-'
                    })
                {
                    return Err("invalid return position".into());
                }
                Ok(host.commands().run_command(&format!(
                    "execute as {} in {} run tp @s {:.3} {:.3} {:.3} {:.3} {:.3}",
                    event.name, dimension, x, y, z, yaw, pitch
                )))
            })();
            match result {
                Ok(true) => {
                    sessions.remove(&event.player);
                    event
                        .replies
                        .push(Text::literal("Returned to editor camera position"));
                }
                Ok(false) => event
                    .replies
                    .push(Text::literal("Could not return to editor camera position")),
                Err(error) => event
                    .replies
                    .push(Text::literal(format!("Editor return failed: {error}"))),
            }
            return mod_api::Flow::Cancel;
        }
        if let Some(args) = event.command.strip_prefix("axiom_horizon_fill ") {
            event.cancelled = true;
            if !self
                .sessions
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(&event.player)
            {
                event.replies.push(Text::literal(
                    "Open the Axiom Horizon editor before editing",
                ));
                return mod_api::Flow::Cancel;
            }
            let result = (|| -> Result<u64, String> {
                let mut fields = args.split_whitespace();
                let dimension = fields.next().ok_or("missing dimension")?;
                let min = core::BlockPos::new(
                    parse_fill_coord(fields.next(), "min x")?,
                    parse_fill_coord(fields.next(), "min y")?,
                    parse_fill_coord(fields.next(), "min z")?,
                );
                let max = core::BlockPos::new(
                    parse_fill_coord(fields.next(), "max x")?,
                    parse_fill_coord(fields.next(), "max y")?,
                    parse_fill_coord(fields.next(), "max z")?,
                );
                let state_name = fields.next().ok_or("missing block state")?;
                if fields.next().is_some() || !valid_dimension_id(dimension) {
                    return Err("invalid fill parameters".into());
                }
                let bounds = core::SelectionBounds { min, max };
                let volume = bounds
                    .volume()
                    .ok_or("selection corners are in the wrong order")?;
                if volume > 1_048_576 {
                    return Err("selection exceeds the 1,048,576 block limit".into());
                }
                let size_x = i64::from(max.x) - i64::from(min.x) + 1;
                let size_z = i64::from(max.z) - i64::from(min.z) + 1;
                let columns = size_x
                    .checked_mul(size_z)
                    .ok_or("selection dimensions overflow")?;
                if columns > 65_536 {
                    return Err("selection exceeds the 65,536 column limit".into());
                }
                let block = host
                    .block_state_id(state_name)
                    .ok_or("unknown or invalid block state")?;
                let height = u32::try_from(i64::from(max.y) - i64::from(min.y) + 1)
                    .map_err(|_| "invalid selection height")?;
                let level = host
                    .level(dimension)
                    .ok_or("the selected dimension is not loaded")?;
                let mut changes = Vec::with_capacity(volume as usize);
                for y in min.y..=max.y {
                    for z in min.z..=max.z {
                        for x in min.x..=max.x {
                            let before = level
                                .block_state(host, [x, y, z])
                                .ok_or("selection includes an unloaded or out-of-world block")?;
                            if before != block {
                                changes.push(core::BlockChange {
                                    position: [x, y, z],
                                    before,
                                    after: block,
                                });
                            }
                        }
                    }
                }
                if changes.is_empty() {
                    return Ok(0);
                }
                let mut runs = Vec::with_capacity(columns as usize);
                for z in min.z..=max.z {
                    for x in min.x..=max.x {
                        runs.push(BlockRun {
                            x,
                            z,
                            y: min.y,
                            height,
                            surface: None,
                            block: 0,
                            only: None,
                        });
                    }
                }
                let changed = host.edit_blocks(
                    dimension,
                    &BlockEdit {
                        palette: vec![block],
                        filters: Vec::new(),
                        runs,
                    },
                )?;
                self.histories
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .entry((event.player, dimension.into()))
                    .or_insert_with(|| core::EditHistory::with_limits(32, 1_048_576))
                    .record(changes);
                Ok(changed)
            })();
            match result {
                Ok(changed) => event.replies.push(Text::literal(format!(
                    "Filled selection: {changed} blocks changed"
                ))),
                Err(error) => event
                    .replies
                    .push(Text::literal(format!("Fill failed: {error}"))),
            }
            return mod_api::Flow::Cancel;
        }
        if let Some(args) = event.command.strip_prefix("axiom_horizon_history ") {
            event.cancelled = true;
            if !self
                .sessions
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(&event.player)
            {
                event.replies.push(Text::literal(
                    "Open the Axiom Horizon editor before editing",
                ));
                return mod_api::Flow::Cancel;
            }
            let result = (|| -> Result<u64, String> {
                let mut fields = args.split_whitespace();
                let action = fields.next().ok_or("missing history action")?;
                let dimension = fields.next().ok_or("missing dimension")?;
                if fields.next().is_some() || !valid_dimension_id(dimension) {
                    return Err("invalid history parameters".into());
                }
                let player = host.player(event.player).ok_or("player is unavailable")?;
                let player_dimension = player
                    .dimension(host)
                    .ok_or("player dimension is unavailable")?
                    .to_string();
                if player_dimension != dimension {
                    return Err("history only applies in the current dimension".into());
                }
                let key = (event.player, dimension.to_string());
                let (changes, undoing) = {
                    let histories = self.histories.lock().unwrap_or_else(|p| p.into_inner());
                    let history = histories
                        .get(&key)
                        .ok_or("no editor history in this dimension")?;
                    match action {
                        "undo" => (history.next_undo().ok_or("nothing to undo")?.to_vec(), true),
                        "redo" => (
                            history.next_redo().ok_or("nothing to redo")?.to_vec(),
                            false,
                        ),
                        _ => return Err("invalid history action".into()),
                    }
                };
                let level = host.level(dimension).ok_or("dimension is not loaded")?;
                for change in &changes {
                    let pos = change.position;
                    let expected = if undoing { change.after } else { change.before };
                    if level.block_state(host, pos) != Some(expected) {
                        return Err(
                            "a block changed since this edit; history was left intact".into()
                        );
                    }
                }
                let edit = history_edit(&changes, undoing);
                let changed = host.edit_blocks(dimension, &edit)?;
                if changed != changes.len() as u64 {
                    return Err("not all history blocks were changed".into());
                }
                let mut histories = self.histories.lock().unwrap_or_else(|p| p.into_inner());
                let history = histories.get_mut(&key).ok_or("history expired")?;
                match action {
                    "undo" => {
                        history.undo().ok_or("nothing to undo")?;
                    }
                    "redo" => {
                        history.redo().ok_or("nothing to redo")?;
                    }
                    _ => unreachable!(),
                }
                Ok(changed)
            })();
            match result {
                Ok(changed) => event.replies.push(Text::literal(format!(
                    "History applied to {changed} blocks"
                ))),
                Err(error) => event
                    .replies
                    .push(Text::literal(format!("History failed: {error}"))),
            }
            return mod_api::Flow::Cancel;
        }
        if let Some(args) = event.command.strip_prefix("axiom_horizon_paint ") {
            event.cancelled = true;
            if !self
                .sessions
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(&event.player)
            {
                event.replies.push(Text::literal(
                    "Open the Axiom Horizon editor before editing",
                ));
                return mod_api::Flow::Cancel;
            }
            let result = (|| -> Result<u64, String> {
                let mut fields = args.split_whitespace();
                let dimension = fields.next().ok_or("missing dimension")?;
                let center_x = parse_fill_coord(fields.next(), "center x")?;
                let center_z = parse_fill_coord(fields.next(), "center z")?;
                let radius = fields
                    .next()
                    .ok_or("missing radius")?
                    .parse::<i32>()
                    .map_err(|_| "invalid radius")?;
                let state_name = fields.next().ok_or("missing block state")?;
                if fields.next().is_some()
                    || !valid_dimension_id(dimension)
                    || !(1..=32).contains(&radius)
                {
                    return Err("invalid paint parameters".into());
                }
                let block = host
                    .block_state_id(state_name)
                    .ok_or("unknown or invalid block state")?;
                let mut columns = Vec::new();
                for z in -radius..=radius {
                    for x in -radius..=radius {
                        if x * x + z * z <= radius * radius {
                            columns.push((center_x + x, center_z + z));
                        }
                    }
                }
                let heights =
                    host.surface_heights(dimension, &columns, Heightmap::MotionBlockingNoLeaves)?;
                let data = host.read_columns(
                    dimension,
                    &columns,
                    Heightmap::MotionBlockingNoLeaves,
                    (1, 1),
                )?;
                let mut runs = Vec::new();
                let mut changes = Vec::new();
                for (index, ((x, z), height)) in columns.into_iter().zip(heights).enumerate() {
                    let Some(height) = height else { continue };
                    let Some(y) = core::surface_top_block_y(height) else {
                        continue;
                    };
                    let offset = index * 2;
                    if data.blocks.len() < offset + 1 {
                        return Err("incomplete surface read".into());
                    }
                    let state_index = data.blocks[offset] as usize;
                    let before = *data
                        .palette
                        .get(state_index)
                        .ok_or("invalid surface palette index")?;
                    if before == block {
                        continue;
                    }
                    changes.push(core::BlockChange {
                        position: [x, y, z],
                        before,
                        after: block,
                    });
                    runs.push(BlockRun {
                        x,
                        z,
                        y,
                        height: 1,
                        surface: None,
                        block: 0,
                        only: None,
                    });
                }
                if runs.is_empty() {
                    return Ok(0);
                }
                let changed = host.edit_blocks(
                    dimension,
                    &BlockEdit {
                        palette: vec![block],
                        filters: Vec::new(),
                        runs,
                    },
                )?;
                self.histories
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .entry((event.player, dimension.into()))
                    .or_insert_with(|| core::EditHistory::with_limits(32, 1_048_576))
                    .record(changes);
                Ok(changed)
            })();
            match result {
                Ok(changed) => event
                    .replies
                    .push(Text::literal(format!("Painted {changed} surface blocks"))),
                Err(error) => event
                    .replies
                    .push(Text::literal(format!("Paint failed: {error}"))),
            }
            return mod_api::Flow::Cancel;
        }
        let Some(args) = event.command.strip_prefix("axiom_horizon_elevate ") else {
            return mod_api::Flow::Continue;
        };
        event.cancelled = true;
        if !self
            .sessions
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains(&event.player)
        {
            event.replies.push(Text::literal(
                "Open the Axiom Horizon editor before editing",
            ));
            return mod_api::Flow::Cancel;
        }
        let result = (|| -> Result<u64, String> {
            let mut fields = args.split_whitespace();
            let dimension = fields.next().ok_or("missing dimension")?;
            let center_x: i32 = fields
                .next()
                .ok_or("missing x")?
                .parse()
                .map_err(|_| "invalid x")?;
            let center_z: i32 = fields
                .next()
                .ok_or("missing z")?
                .parse()
                .map_err(|_| "invalid z")?;
            let target_y: i32 = fields
                .next()
                .ok_or("missing target height")?
                .parse()
                .map_err(|_| "invalid target height")?;
            let radius: i32 = fields
                .next()
                .ok_or("missing radius")?
                .parse()
                .map_err(|_| "invalid radius")?;
            let mode = fields.next().ok_or("missing mode")?;
            let elevation_mode =
                core::ElevationMode::from_command_name(mode).ok_or("invalid elevation mode")?;
            if fields.next().is_some() || !(1..=32).contains(&radius) {
                return Err("invalid elevation parameters".into());
            }
            let mut columns = Vec::new();
            for z in -radius..=radius {
                for x in -radius..=radius {
                    if x * x + z * z <= radius * radius {
                        columns.push((center_x + x, center_z + z));
                    }
                }
            }
            let heights =
                host.surface_heights(dimension, &columns, Heightmap::MotionBlockingNoLeaves)?;
            let data = host.read_columns(
                dimension,
                &columns,
                Heightmap::MotionBlockingNoLeaves,
                (1, 1),
            )?;
            let mut runs = Vec::new();
            let mut palette = Vec::new();
            for (index, ((x, z), height)) in columns.into_iter().zip(heights).enumerate() {
                let Some(height) = height else { continue };
                let dx = x - center_x;
                let dz = z - center_z;
                let distance = ((dx * dx + dz * dz) as f32).sqrt();
                let next_height = core::apply_elevation(
                    elevation_mode,
                    height,
                    target_y,
                    1.0,
                    distance,
                    radius as f32,
                    core::Falloff::Smooth,
                );
                if next_height == height {
                    continue;
                }
                let offset = index * 2;
                if data.blocks.len() < offset + 2 {
                    return Err("incomplete surface read".into());
                }
                let (y, state_index) = if next_height > height {
                    (height, data.blocks[offset] as usize)
                } else {
                    (height - 1, data.blocks[offset + 1] as usize)
                };
                let state = *data
                    .palette
                    .get(state_index)
                    .ok_or("invalid surface palette index")?;
                let block = if let Some(existing) = palette.iter().position(|s| *s == state) {
                    existing as u32
                } else {
                    palette.push(state);
                    (palette.len() - 1) as u32
                };
                runs.push(BlockRun {
                    x,
                    z,
                    y,
                    height: 1,
                    surface: None,
                    block,
                    only: None,
                });
            }
            host.edit_blocks(
                dimension,
                &BlockEdit {
                    palette,
                    filters: Vec::new(),
                    runs,
                },
            )
        })();
        match result {
            Ok(changed) => event.replies.push(Text::literal(format!(
                "Elevation applied to {changed} blocks"
            ))),
            Err(error) => event
                .replies
                .push(Text::literal(format!("Elevation failed: {error}"))),
        }
        mod_api::Flow::Cancel
    }

    fn player_logged_out(&self, _: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        self.sessions
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&event.player);
        self.histories
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|(player, _), _| *player != event.player);
    }

    fn render_level_stage(&self, host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        if !matches!(&event.stage, RenderLevelStage::AfterLevel) {
            return;
        }

        let editor = self
            .editor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut lines = Vec::new();
        if host.mod_screen() == Some(MOD_ID) && editor.active_tool == core::ActiveTool::Elevation {
            if let Some((_, hit)) = host.view_hit() {
                let radius = *self.radius.lock().unwrap_or_else(|p| p.into_inner()) as i32;
                let mut columns = Vec::new();
                for z in -radius..=radius {
                    for x in -radius..=radius {
                        if x * x + z * z <= radius * radius {
                            columns.push((hit.block_x + x, hit.block_z + z));
                        }
                    }
                }
                if let Ok(heights) =
                    host.client_surface_heights(&columns, Heightmap::MotionBlockingNoLeaves)
                {
                    let mode = *self
                        .elevation_mode
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    let target_y = hit.block_y.saturating_add(1);
                    let mut quads = Vec::new();
                    for ((x, z), h) in columns.into_iter().zip(heights) {
                        if let Some(y) = h {
                            let dx = x - hit.block_x;
                            let dz = z - hit.block_z;
                            let distance = ((dx * dx + dz * dz) as f32).sqrt();
                            let next_height = core::apply_elevation(
                                mode,
                                y,
                                target_y,
                                1.0,
                                distance,
                                radius as f32,
                                core::Falloff::Smooth,
                            );
                            if next_height == y {
                                continue;
                            }
                            let bottom = if next_height < y {
                                f64::from(y - 1)
                            } else {
                                f64::from(y)
                            };
                            let top = bottom + 1.0;
                            let x0 = f64::from(x);
                            let x1 = x0 + 1.0;
                            let z0 = f64::from(z);
                            let z1 = z0 + 1.0;
                            let (color, fill) = match mode {
                                core::ElevationMode::Lower => (0xFFFF766E, 0x55FF554D),
                                core::ElevationMode::Raise => (0xFF60E8A5, 0x5560E8A5),
                                _ => (0xFF72B7FF, 0x5572B7FF),
                            };
                            quads.push(WorldQuad::new(
                                [[x0, top, z0], [x0, top, z1], [x1, top, z1], [x1, top, z0]],
                                fill,
                                WorldDepth::Tested,
                            ));
                            for (from, to) in [
                                ([x0, bottom, z0], [x0, top, z0]),
                                ([x0, bottom, z1], [x0, top, z1]),
                                ([x1, bottom, z0], [x1, top, z0]),
                                ([x1, bottom, z1], [x1, top, z1]),
                                ([x0, top, z0], [x1, top, z0]),
                                ([x1, top, z0], [x1, top, z1]),
                                ([x1, top, z1], [x0, top, z1]),
                                ([x0, top, z1], [x0, top, z0]),
                                ([x0, bottom, z0], [x1, bottom, z0]),
                                ([x1, bottom, z0], [x1, bottom, z1]),
                                ([x1, bottom, z1], [x0, bottom, z1]),
                                ([x0, bottom, z1], [x0, bottom, z0]),
                            ] {
                                lines.push(WorldLine::new(
                                    from,
                                    to,
                                    color,
                                    2.0,
                                    WorldDepth::Tested,
                                ));
                            }
                        }
                    }
                    let _ = event.draw.quads(&quads);
                }
            }
        }
        if host.mod_screen() == Some(MOD_ID) && editor.active_tool == core::ActiveTool::Painter {
            if let Some((_, hit)) = host.view_hit() {
                let radius = *self.radius.lock().unwrap_or_else(|p| p.into_inner()) as i32;
                let mut columns = Vec::new();
                for z in -radius..=radius {
                    for x in -radius..=radius {
                        if x * x + z * z <= radius * radius {
                            columns.push((hit.block_x + x, hit.block_z + z));
                        }
                    }
                }
                if let Ok(heights) =
                    host.client_surface_heights(&columns, Heightmap::MotionBlockingNoLeaves)
                {
                    let mut quads = Vec::new();
                    for ((x, z), height) in columns.into_iter().zip(heights) {
                        let Some(height) = height else { continue };
                        let Some(y) = core::surface_top_block_y(height) else {
                            continue;
                        };
                        let top = f64::from(y) + 1.01;
                        let x0 = f64::from(x);
                        let x1 = x0 + 1.0;
                        let z0 = f64::from(z);
                        let z1 = z0 + 1.0;
                        quads.push(WorldQuad::new(
                            [[x0, top, z0], [x0, top, z1], [x1, top, z1], [x1, top, z0]],
                            0x5565D6FF,
                            WorldDepth::Tested,
                        ));
                        for (from, to) in [
                            ([x0, top, z0], [x0, top, z1]),
                            ([x0, top, z1], [x1, top, z1]),
                            ([x1, top, z1], [x1, top, z0]),
                            ([x1, top, z0], [x0, top, z0]),
                        ] {
                            lines.push(WorldLine::new(
                                from,
                                to,
                                0xFF65D6FF,
                                2.0,
                                WorldDepth::Tested,
                            ));
                        }
                    }
                    let _ = event.draw.quads(&quads);
                }
            }
        }
        let Some(bounds) = editor.selection() else {
            let _ = event.draw.lines(&lines);
            return;
        };

        let min = [
            f64::from(bounds.min.x),
            f64::from(bounds.min.y),
            f64::from(bounds.min.z),
        ];
        let max = [
            f64::from(bounds.max.x) + 1.0,
            f64::from(bounds.max.y) + 1.0,
            f64::from(bounds.max.z) + 1.0,
        ];
        let corners = [
            [min[0], min[1], min[2]],
            [max[0], min[1], min[2]],
            [max[0], min[1], max[2]],
            [min[0], min[1], max[2]],
            [min[0], max[1], min[2]],
            [max[0], max[1], min[2]],
            [max[0], max[1], max[2]],
            [min[0], max[1], max[2]],
        ];
        let edges = [
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 4),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ];
        lines.extend(
            edges
                .into_iter()
                .map(|(from, to)| {
                    WorldLine::new(
                        corners[from],
                        corners[to],
                        0xFF53D6C4,
                        2.0,
                        WorldDepth::Tested,
                    )
                })
                .collect::<Vec<_>>(),
        );
        let _ = event.draw.lines(&lines);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() != Some(MOD_ID) {
            return;
        }

        let target = host
            .view_hit()
            .map(|(_, hit)| [hit.block_x, hit.block_y, hit.block_z]);
        let editor = self
            .editor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ui::draw_editor(
            event.draw,
            editor.active_tool,
            *self.radius.lock().unwrap_or_else(|p| p.into_inner()),
            *self
                .elevation_mode
                .lock()
                .unwrap_or_else(|p| p.into_inner()),
            *self.panel_widths.lock().unwrap_or_else(|p| p.into_inner()),
            *self.panel_state.lock().unwrap_or_else(|p| p.into_inner()),
            target,
        );
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return mod_api::Flow::Continue;
        }
        let mouse = event.screen.mouse;
        let rect = event.screen.rect;
        let (left_width, right_width) = self
            .panel_widths
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .unwrap_or_else(|| ui::panel_widths(rect[2]));

        if event.button == 0 && (mouse[0] - left_width).abs() <= 4.0 {
            *self.resize_drag.lock().unwrap_or_else(|p| p.into_inner()) = Some(true);
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        if event.button == 0 && (mouse[0] - (rect[2] - right_width)).abs() <= 4.0 {
            *self.resize_drag.lock().unwrap_or_else(|p| p.into_inner()) = Some(false);
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }

        let mut editor = self
            .editor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if event.button == 0 {
            let panel_state = *self.panel_state.lock().unwrap_or_else(|p| p.into_inner());
            let action =
                ui::right_action(mouse, rect[2], Some((left_width, right_width)), panel_state)
                    .or_else(|| {
                        ui::tool_at(
                            mouse,
                            editor.active_tool,
                            rect[2],
                            *self.radius.lock().unwrap_or_else(|p| p.into_inner()),
                            Some((left_width, right_width)),
                            panel_state,
                        )
                    });
            if let Some(action) = action {
                match action {
                    ui::UiAction::Tool(tool) => editor.active_tool = tool,
                    ui::UiAction::Radius(delta) => {
                        let mut radius = self.radius.lock().unwrap_or_else(|p| p.into_inner());
                        *radius = if delta == 0 {
                            4
                        } else {
                            ((*radius as i32 + delta).clamp(1, 32)) as u32
                        };
                    }
                    ui::UiAction::ToggleElevationMenu => {
                        let mut panel = self.panel_state.lock().unwrap_or_else(|p| p.into_inner());
                        panel.elevation_menu_open = !panel.elevation_menu_open;
                    }
                    ui::UiAction::SetElevationMode(mode) => {
                        *self
                            .elevation_mode
                            .lock()
                            .unwrap_or_else(|p| p.into_inner()) = mode;
                        self.panel_state
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .elevation_menu_open = false;
                    }
                    ui::UiAction::RightTab(tab) => {
                        self.panel_state
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .selected_tab = tab;
                    }
                    ui::UiAction::ToggleSection(section) => {
                        self.panel_state
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .toggle(section);
                    }
                }
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            }
        }

        if ui::panel_contains(mouse, rect[2], Some((left_width, right_width))) {
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        if event.button == 0 || event.button == 1 {
            match editor.active_tool {
                core::ActiveTool::Elevation => {
                    if let Some((_, hit)) = host.view_hit() {
                        self.pending_edits
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .push(PendingElevation {
                                button: event.button,
                                block: [hit.block_x, hit.block_y, hit.block_z],
                            });
                    }
                }
                core::ActiveTool::Painter if event.button == 0 => {
                    if let Some((_, hit)) = host.view_hit() {
                        let block_state = host
                            .local_held_stack(Hand::Main)
                            .and_then(|stack| host.item_block(stack.item()))
                            .and_then(|block| host.block_state_default(block))
                            .and_then(|state| host.block_state_string(state));
                        if let Some(block_state) = block_state {
                            let dimension = host
                                .camera()
                                .map(|camera| camera.dimension)
                                .unwrap_or_else(|| "minecraft:overworld".into());
                            self.pending_paints
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .push(PendingPaint {
                                    dimension,
                                    center: [hit.block_x, hit.block_z],
                                    block_state,
                                });
                        }
                    }
                }
                core::ActiveTool::Selection => {
                    if let Some((_, hit)) = host.view_hit() {
                        let pos = core::BlockPos::new(hit.block_x, hit.block_y, hit.block_z);
                        if event.button == 0 {
                            editor.set_first_corner(pos);
                        } else {
                            editor.set_second_corner(pos);
                        }
                    }
                }
                _ => {}
            }
        }
        event.cancelled = true;
        mod_api::Flow::Cancel
    }
}

fn movement_key(key: &str) -> Option<&'static str> {
    match key {
        "key.keyboard.w" => Some("key.keyboard.w"),
        "key.keyboard.a" => Some("key.keyboard.a"),
        "key.keyboard.s" => Some("key.keyboard.s"),
        "key.keyboard.d" => Some("key.keyboard.d"),
        "key.keyboard.space" => Some("key.keyboard.space"),
        "key.keyboard.left.shift" => Some("key.keyboard.left.shift"),
        "key.keyboard.left.control" => Some("key.keyboard.left.control"),
        _ => None,
    }
}

fn history_edit(changes: &[core::BlockChange<mod_api::BlockState>], undoing: bool) -> BlockEdit {
    let mut palette = Vec::new();
    let mut palette_indices = HashMap::new();
    let mut runs = Vec::with_capacity(changes.len());
    for change in changes {
        let state = if undoing { change.before } else { change.after };
        let block = *palette_indices.entry(state).or_insert_with(|| {
            palette.push(state);
            (palette.len() - 1) as u32
        });
        runs.push(BlockRun {
            x: change.position[0],
            z: change.position[2],
            y: change.position[1],
            height: 1,
            surface: None,
            block,
            only: None,
        });
    }
    BlockEdit {
        palette,
        filters: Vec::new(),
        runs,
    }
}

fn parse_fill_coord(value: Option<&str>, label: &str) -> Result<i32, String> {
    let value = value.ok_or_else(|| format!("missing {label}"))?;
    let coordinate = value
        .parse::<i32>()
        .map_err(|_| format!("invalid {label}"))?;
    if !(-30_000_000..=30_000_000).contains(&coordinate) {
        return Err(format!("{label} is outside the supported world bounds"));
    }
    if label.ends_with('y') && !(-2_048..=4_096).contains(&coordinate) {
        return Err(format!("{label} is outside the supported build height"));
    }
    Ok(coordinate)
}

fn valid_dimension_id(value: &str) -> bool {
    let Some((namespace, path)) = value.split_once(':') else {
        return false;
    };
    !namespace.is_empty()
        && !path.is_empty()
        && namespace.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-' || c == '.'
        })
        && path.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.' | '/')
        })
}
