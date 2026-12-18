pub mod core;
mod ui;

use mod_api::{
    self, BlockEdit, BlockRun, CameraPoseEvent, ClientHost, ClientTickPostEvent, ClipBlock,
    ClipFluid, Hand, Heightmap, Hooks, InputKeyEvent, KeyAction, KeyConflictContext,
    KeyRegistration, MouseButtonPreEvent, PlayerCommandEvent, PlayerLoggedOutEvent, Registrar,
    RegistrationContext, RenderLevelStage, RenderLevelStageEvent, ScreenKeyPressedPreEvent,
    ScreenKeyReleasedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent,
    ScreenRenderPostEvent, ServerHost, Text, WindowResizeEvent, WorldDepth, WorldLine, WorldQuad,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};

const MOD_ID: &str = "axiom_horizon";
const OPEN_EDITOR: &str = "open_editor";

struct Mod {
    editor: Mutex<core::EditorState>,
    radius: Mutex<u32>,
    elevation_mode: Mutex<core::ElevationMode>,
    camera: Mutex<Option<EditorCamera>>,
    sessions: Mutex<HashSet<u128>>,
    movement_keys: Mutex<HashSet<&'static str>>,
    close_requested: Mutex<bool>,
    pending_edits: Mutex<Vec<PendingElevation>>,
    pending_fills: Mutex<Vec<PendingFill>>,
    pending_paints: Mutex<Vec<PendingPaint>>,
    pending_history: Mutex<Vec<HistoryAction>>,
    histories: Mutex<HashMap<(u128, String), core::EditHistory<mod_api::BlockState>>>,
    panel_widths: Mutex<Option<(f32, f32)>>,
    viewport_size: Mutex<Option<[f32; 2]>>,
    resize_drag: Mutex<Option<bool>>,
    panel_state: Mutex<ui::PanelState>,
}

struct HorizonOperationWorld<'a> {
    host: &'a mut dyn ServerHost,
    dimension: String,
    level: mod_api::LevelRef,
}

impl<'a> HorizonOperationWorld<'a> {
    fn new(host: &'a mut dyn ServerHost, dimension: &str) -> Result<Self, String> {
        let level = host
            .level(dimension)
            .ok_or("the selected dimension is not loaded")?;
        Ok(Self {
            host,
            dimension: dimension.to_owned(),
            level,
        })
    }
}

impl core::OperationWorld<mod_api::BlockState> for HorizonOperationWorld<'_> {
    fn in_world_bounds(
        &mut self,
        world: &core::WorldIdentity,
        position: [i32; 3],
    ) -> Result<Option<bool>, String> {
        if world.dimension() != self.dimension {
            return Err("operation dimension does not match the validated world".into());
        }
        Ok(self.level.in_world_bounds(self.host, position))
    }

    fn read_block(
        &mut self,
        world: &core::WorldIdentity,
        position: [i32; 3],
    ) -> Result<Option<mod_api::BlockState>, String> {
        if world.dimension() != self.dimension {
            return Err("operation dimension does not match the validated world".into());
        }
        Ok(self.level.block_state(self.host, position))
    }

    fn write_blocks(
        &mut self,
        world: &core::WorldIdentity,
        writes: &[core::BlockWrite<mod_api::BlockState>],
    ) -> Result<u64, String> {
        if world.dimension() != self.dimension {
            return Err("operation dimension does not match the validated world".into());
        }
        let mut palette = Vec::new();
        let mut palette_indices = HashMap::new();
        let mut runs: Vec<BlockRun> = Vec::new();
        for write in writes {
            let block = *palette_indices.entry(write.replacement).or_insert_with(|| {
                palette.push(write.replacement);
                (palette.len() - 1) as u32
            });
            let [x, y, z] = write.position;
            let can_extend = runs.last().is_some_and(|run| {
                run.x == x
                    && run.z == z
                    && run.block == block
                    && i32::try_from(run.height)
                        .ok()
                        .and_then(|height| run.y.checked_add(height))
                        == Some(y)
            });
            if can_extend {
                if let Some(run) = runs.last_mut() {
                    run.height += 1;
                }
            } else {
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
        }

        self.host.edit_blocks(
            world.dimension(),
            &BlockEdit {
                palette,
                filters: Vec::new(),
                runs,
            },
        )
    }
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
            close_requested: Mutex::new(false),
            pending_edits: Mutex::new(Vec::new()),
            pending_fills: Mutex::new(Vec::new()),
            pending_paints: Mutex::new(Vec::new()),
            pending_history: Mutex::new(Vec::new()),
            histories: Mutex::new(HashMap::new()),
            panel_widths: Mutex::new(None),
            viewport_size: Mutex::new(None),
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

    fn apply_and_record(
        &self,
        player: u128,
        mut operation: core::EditOperation<mod_api::BlockState>,
        world: &mut HorizonOperationWorld<'_>,
    ) -> Result<u64, String> {
        let key = (player, operation.world().dimension().to_owned());
        {
            let mut histories = self.histories.lock().unwrap_or_else(|p| p.into_inner());
            let history = histories
                .entry(key.clone())
                .or_insert_with(|| core::EditHistory::with_limits(32, 1_048_576));
            history
                .ensure_can_record(&operation)
                .map_err(|error| error.to_string())?;
        }

        match core::execute_operation(&mut operation, core::OperationTransition::Apply, world) {
            Ok(changed) => {
                let mut histories = self.histories.lock().unwrap_or_else(|p| p.into_inner());
                let history = histories
                    .entry(key.clone())
                    .or_insert_with(|| core::EditHistory::with_limits(32, 1_048_576));
                match history.record(operation) {
                    Ok(()) => Ok(changed),
                    Err((error, mut operation)) => {
                        drop(histories);
                        match core::execute_operation(
                            &mut operation,
                            core::OperationTransition::Undo,
                            world,
                        ) {
                            Ok(_) => Err(format!(
                                "edit applied but history registration failed; changes were restored: {error}"
                            )),
                            Err(rollback) => Err(format!(
                                "edit applied but history registration and rollback failed: {error}; {rollback}"
                            )),
                        }
                    }
                }
            }
            Err(error) => {
                let Some(residual) = operation.applied_subset() else {
                    return Err(error.to_string());
                };
                let retained = residual.change_count();
                let mut histories = self.histories.lock().unwrap_or_else(|p| p.into_inner());
                let history = histories
                    .entry(key.clone())
                    .or_insert_with(|| core::EditHistory::with_limits(32, 1_048_576));
                match history.record(residual) {
                    Ok(()) => Err(format!(
                        "{error}; {retained} blocks remain applied and were recorded for Undo"
                    )),
                    Err((history_error, mut residual)) => {
                        drop(histories);
                        match core::execute_operation(
                            &mut residual,
                            core::OperationTransition::Undo,
                            world,
                        ) {
                            Ok(_) => Err(format!(
                                "{error}; the partial edit was restored because history rejected it: {history_error}"
                            )),
                            Err(rollback) => Err(format!(
                                "{error}; history rejected the partial edit and rollback failed: {history_error}; {rollback}"
                            )),
                        }
                    }
                }
            }
        }
    }

    fn current_cursor_block(&self, host: &dyn ClientHost) -> Option<[i32; 3]> {
        let viewport = (*self.viewport_size.lock().unwrap_or_else(|p| p.into_inner()))?;
        let cursor = host.cursor();
        let sizes = *self.panel_widths.lock().unwrap_or_else(|p| p.into_inner());
        if ui::panel_contains(cursor, viewport[0], sizes) {
            return None;
        }
        cursor_block(host, cursor, [0.0, 0.0, viewport[0], viewport[1]])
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
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let editor_open = host.mod_screen() == Some(MOD_ID);
        if !editor_open && !host.playing() {
            return;
        }
        let right_shift = host.consume_click(MOD_ID, OPEN_EDITOR);
        if editor_open {
            let close_requested = std::mem::take(
                &mut *self
                    .close_requested
                    .lock()
                    .unwrap_or_else(|p| p.into_inner()),
            );
            if close_requested {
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
                return;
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
                let right = [-forward[1], forward[0]];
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
        if !right_shift {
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

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        if host.mod_screen() != Some(MOD_ID) {
            return;
        }
        if event.key == "key.keyboard.right.shift" && event.action == KeyAction::Press {
            *self
                .close_requested
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = true;
        }
        let Some(key) = movement_key(event.key) else {
            return;
        };
        let mut movement = self.movement_keys.lock().unwrap_or_else(|p| p.into_inner());
        match event.action {
            KeyAction::Press | KeyAction::Repeat => {
                movement.insert(key);
            }
            KeyAction::Release => {
                movement.remove(key);
            }
        }
    }

    fn window_resize(&self, _: &mut dyn ClientHost, event: &mut WindowResizeEvent) {
        *self.viewport_size.lock().unwrap_or_else(|p| p.into_inner()) =
            Some([event.gui_width as f32, event.gui_height as f32]);
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        if host.mod_screen() == Some(MOD_ID) && event.key == "key.keyboard.escape" {
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        if host.mod_screen() == Some(MOD_ID) && event.key == "key.keyboard.right.shift" {
            if !event.repeat {
                *self
                    .close_requested
                    .lock()
                    .unwrap_or_else(|p| p.into_inner()) = true;
            }
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        if host.mod_screen() == Some(MOD_ID) {
            if let Some(key) = movement_key(event.key) {
                self.movement_keys
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(key);
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            }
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
        if host.mod_screen() == Some(MOD_ID)
            && !event.repeat
            && matches!(
                event.key,
                "key.keyboard.enter" | "key.keyboard.keypad.enter"
            )
        {
            let confirmed = self
                .editor
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .confirm_selection();
            if confirmed {
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            }
        }
        if host.mod_screen() == Some(MOD_ID)
            && !event.repeat
            && event.key == "key.keyboard.backspace"
            && self
                .editor
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clear_selection()
        {
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        if host.mod_screen() == Some(MOD_ID) && event.key == "key.keyboard.f" && !event.repeat {
            let editor = self.editor.lock().unwrap_or_else(|p| p.into_inner());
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
                .and_then(|state| host.block_state_string(state))
                .or_else(|| {
                    host.block_state_id("minecraft:air")
                        .and_then(|state| host.block_state_string(state))
                })
                .unwrap_or_else(|| "minecraft:air".to_owned());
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
        if host.mod_screen() == Some(MOD_ID) {
            if let Some(key) = movement_key(event.key) {
                self.movement_keys
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(key);
                event.cancelled = true;
                return mod_api::Flow::Cancel;
            }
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
                    l = (l + event.delta[0]).clamp(132.0, (size * 0.38).max(132.0));
                } else {
                    r = (r - event.delta[0]).clamp(132.0, (size * 0.38).max(132.0));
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
                let mut planned_changes = Vec::with_capacity(volume as usize);
                for y in min.y..=max.y {
                    for z in min.z..=max.z {
                        for x in min.x..=max.x {
                            planned_changes.push(core::PlannedBlockChange::new([x, y, z], block));
                        }
                    }
                }
                let plan = core::PlannedOperation::new(
                    core::WorldIdentity::new(dimension),
                    core::OperationMetadata::new(
                        core::OperationKind::FillSelection,
                        "Fill Selection",
                    ),
                    planned_changes,
                )
                .map_err(|error| error.to_string())?;
                let mut world = HorizonOperationWorld::new(host, dimension)?;
                let Some(operation) = plan.validate(&mut world).map_err(|e| e.to_string())? else {
                    return Ok(0);
                };
                self.apply_and_record(event.player, operation, &mut world)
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
                let mut world = HorizonOperationWorld::new(host, dimension)?;
                let (mut operation, direction) = {
                    let mut histories = self.histories.lock().unwrap_or_else(|p| p.into_inner());
                    let history = histories
                        .get_mut(&key)
                        .ok_or("no editor history in this dimension")?;
                    match action {
                        "undo" => (
                            history.take_undo().ok_or("nothing to undo")?,
                            core::HistoryDirection::Undo,
                        ),
                        "redo" => (
                            history.take_redo().ok_or("nothing to redo")?,
                            core::HistoryDirection::Redo,
                        ),
                        _ => return Err("invalid history action".into()),
                    }
                };
                if operation.world().dimension() != dimension {
                    let mut histories = self.histories.lock().unwrap_or_else(|p| p.into_inner());
                    if let Some(history) = histories.get_mut(&key) {
                        let _ = match direction {
                            core::HistoryDirection::Undo => history.restore_undo(operation),
                            core::HistoryDirection::Redo => history.restore_redo(operation),
                        };
                    }
                    return Err("history operation belongs to a different dimension".into());
                }
                let transition = match direction {
                    core::HistoryDirection::Undo => core::OperationTransition::Undo,
                    core::HistoryDirection::Redo => core::OperationTransition::Redo,
                };
                match core::execute_operation(&mut operation, transition, &mut world) {
                    Ok(changed) => {
                        let mut histories =
                            self.histories.lock().unwrap_or_else(|p| p.into_inner());
                        let history = histories.get_mut(&key).ok_or("history expired")?;
                        let moved = match direction {
                            core::HistoryDirection::Undo => history.complete_undo(operation),
                            core::HistoryDirection::Redo => history.complete_redo(operation),
                        };
                        if let Err((error, operation)) = moved {
                            let restored = match direction {
                                core::HistoryDirection::Undo => history.restore_undo(operation),
                                core::HistoryDirection::Redo => history.restore_redo(operation),
                            };
                            if let Err((restore_error, _)) = restored {
                                return Err(format!(
                                    "history transition failed: {error}; restoring it failed: {restore_error}"
                                ));
                            }
                            return Err(error.to_string());
                        }
                        Ok(changed)
                    }
                    Err(error) => {
                        let mut histories =
                            self.histories.lock().unwrap_or_else(|p| p.into_inner());
                        let history = histories.get_mut(&key).ok_or("history expired")?;
                        let restored = match direction {
                            core::HistoryDirection::Undo => history.restore_undo(operation),
                            core::HistoryDirection::Redo => history.restore_redo(operation),
                        };
                        restored.map_err(|(restore_error, _)| {
                            format!(
                                "history failed: {error}; could not restore entry: {restore_error}"
                            )
                        })?;
                        Err(error.to_string())
                    }
                }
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
                let mut planned_changes = Vec::new();
                for ((x, z), height) in columns.into_iter().zip(heights) {
                    let Some(height) = height else { continue };
                    let Some(y) = core::surface_top_block_y(height) else {
                        continue;
                    };
                    planned_changes.push(core::PlannedBlockChange::new([x, y, z], block));
                }
                if planned_changes.is_empty() {
                    return Ok(0);
                }
                let plan = core::PlannedOperation::new(
                    core::WorldIdentity::new(dimension),
                    core::OperationMetadata::new(core::OperationKind::Painter, "Painter"),
                    planned_changes,
                )
                .map_err(|error| error.to_string())?;
                let mut world = HorizonOperationWorld::new(host, dimension)?;
                let Some(operation) = plan.validate(&mut world).map_err(|e| e.to_string())? else {
                    return Ok(0);
                };
                self.apply_and_record(event.player, operation, &mut world)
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
            let center_x = parse_fill_coord(fields.next(), "center x")?;
            let center_z = parse_fill_coord(fields.next(), "center z")?;
            let target_y = fields
                .next()
                .ok_or("missing target height")?
                .parse::<i32>()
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
            let mut planned_changes = Vec::new();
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
                    (
                        height.checked_sub(1).ok_or("surface height underflow")?,
                        data.blocks[offset + 1] as usize,
                    )
                };
                let state = *data
                    .palette
                    .get(state_index)
                    .ok_or("invalid surface palette index")?;
                planned_changes.push(core::PlannedBlockChange::new([x, y, z], state));
            }
            if planned_changes.is_empty() {
                return Ok(0);
            }
            let operation_label = format!("Elevation: {}", elevation_mode.label());
            let plan = core::PlannedOperation::new(
                core::WorldIdentity::new(dimension),
                core::OperationMetadata::new(core::OperationKind::Elevation, operation_label),
                planned_changes,
            )
            .map_err(|error| error.to_string())?;
            let mut world = HorizonOperationWorld::new(host, dimension)?;
            let Some(operation) = plan.validate(&mut world).map_err(|e| e.to_string())? else {
                return Ok(0);
            };
            self.apply_and_record(event.player, operation, &mut world)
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
            if let Some(hit) = self.current_cursor_block(host) {
                let radius = *self.radius.lock().unwrap_or_else(|p| p.into_inner()) as i32;
                let mut columns = Vec::new();
                for z in -radius..=radius {
                    for x in -radius..=radius {
                        if x * x + z * z <= radius * radius {
                            columns.push((hit[0] + x, hit[2] + z));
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
                    let target_y = hit[1].saturating_add(1);
                    let mut quads = Vec::new();
                    for ((x, z), h) in columns.into_iter().zip(heights) {
                        if let Some(y) = h {
                            let dx = x - hit[0];
                            let dz = z - hit[2];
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
            if let Some(hit) = self.current_cursor_block(host) {
                let radius = *self.radius.lock().unwrap_or_else(|p| p.into_inner()) as i32;
                let mut columns = Vec::new();
                for z in -radius..=radius {
                    for x in -radius..=radius {
                        if x * x + z * z <= radius * radius {
                            columns.push((hit[0] + x, hit[2] + z));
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
        let preview_bounds = editor.selection().or_else(|| {
            if host.mod_screen() != Some(MOD_ID)
                || editor.active_tool != core::ActiveTool::Selection
            {
                return None;
            }
            let first = editor.first_corner()?;
            let endpoint = if let Some(second) = editor.second_corner() {
                second
            } else {
                let hit = self.current_cursor_block(host)?;
                core::BlockPos::new(hit[0], hit[1], hit[2])
            };
            Some(core::Selection::new(first, endpoint).bounds())
        });
        let selection_confirmed = editor.selection().is_some();
        let Some(bounds) = preview_bounds else {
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
        let selection_color = if selection_confirmed {
            0xFF53D6C4
        } else {
            0xFFFFD166
        };
        lines.extend(
            edges
                .into_iter()
                .map(|(from, to)| {
                    WorldLine::new(
                        corners[from],
                        corners[to],
                        selection_color,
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

        let rect = event.screen.rect;
        *self.viewport_size.lock().unwrap_or_else(|p| p.into_inner()) = Some([rect[2], rect[3]]);
        let target = cursor_block(host, event.screen.mouse, rect);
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
            event.screen.mouse,
        );
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> mod_api::Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return mod_api::Flow::Continue;
        }
        let width = event.screen.rect[2];
        let sizes = *self.panel_widths.lock().unwrap_or_else(|p| p.into_inner());
        let (left, right) = sizes.unwrap_or_else(|| ui::panel_widths(width));
        let x = event.screen.mouse[0];
        if x <= left {
            let mut state = self.panel_state.lock().unwrap_or_else(|p| p.into_inner());
            let cell = ((left - 20.0) / 6.0 - 2.0).min(28.0);
            let content_height = 56.0 + 6.0 * (cell + 2.0) + 10.0 + 230.0;
            let max_scroll = (content_height - event.screen.rect[3]).max(0.0);
            state.left_scroll =
                (state.left_scroll - event.scroll[1] as f32 * 24.0).clamp(0.0, max_scroll);
        } else if x >= width - right {
            let mut state = self.panel_state.lock().unwrap_or_else(|p| p.into_inner());
            let max_scroll = (542.0 - event.screen.rect[3]).max(0.0);
            state.right_scroll =
                (state.right_scroll - event.scroll[1] as f32 * 24.0).clamp(0.0, max_scroll);
        } else {
            return mod_api::Flow::Continue;
        }
        event.cancelled = true;
        mod_api::Flow::Cancel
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
                    if let Some(hit) = cursor_block(host, mouse, rect) {
                        self.pending_edits
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .push(PendingElevation {
                                button: event.button,
                                block: hit,
                            });
                    }
                }
                core::ActiveTool::Painter if event.button == 0 => {
                    if let Some(hit) = cursor_block(host, mouse, rect) {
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
                                    center: [hit[0], hit[2]],
                                    block_state,
                                });
                        }
                    }
                }
                core::ActiveTool::Selection => {
                    if let Some(hit) = cursor_block(host, mouse, rect) {
                        let pos = core::BlockPos::new(hit[0], hit[1], hit[2]);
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

fn cursor_block(host: &dyn ClientHost, cursor: [f32; 2], rect: [f32; 4]) -> Option<[i32; 3]> {
    let [x, y, width, height] = rect;
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return None;
    }
    let camera = host.camera()?;
    let ray = core::cursor_ray(
        camera.position,
        f64::from(camera.yaw),
        f64::from(camera.pitch),
        f64::from(camera.fov_degrees),
        [f64::from(cursor[0] - x), f64::from(cursor[1] - y)],
        [f64::from(width), f64::from(height)],
    )
    .ok()?;
    let reach = f64::from(camera.far);
    if !reach.is_finite() || reach <= 0.0 {
        return None;
    }
    let to = [
        ray.origin[0] + ray.direction[0] * reach,
        ray.origin[1] + ray.direction[1] * reach,
        ray.origin[2] + ray.direction[2] * reach,
    ];
    let level = host.level(&camera.dimension)?;
    let hit = level.clip(host, ray.origin, to, ClipBlock::Outline, ClipFluid::None)?;
    (!hit.miss && !hit.world_border).then_some(hit.block)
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
