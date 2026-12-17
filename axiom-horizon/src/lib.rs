pub mod core;
mod ui;

use mod_api::{
    self, BlockEdit, BlockRun, ClientHost, ClientTickPostEvent, Heightmap, Hooks,
    KeyConflictContext, KeyRegistration, MouseButtonPreEvent, PlayerCommandEvent, Registrar,
    RegistrationContext, RenderLevelStage, RenderLevelStageEvent, ScreenMouseButtonPressedPreEvent,
    ScreenRenderPostEvent, ServerHost, Text, WorldDepth, WorldLine,
};
use std::sync::Mutex;

const MOD_ID: &str = "axiom_horizon";
const OPEN_EDITOR: &str = "open_editor";
const OPEN_EDITOR_RIGHT_SHIFT: &str = "open_editor_right_shift";

struct Mod {
    editor: Mutex<core::EditorState>,
    radius: Mutex<u32>,
    lower: Mutex<bool>,
}

impl Default for Mod {
    fn default() -> Self {
        Self {
            editor: Mutex::default(),
            radius: Mutex::new(4),
            lower: Mutex::new(false),
        }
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
        if !right_shift && !m_key {
            return;
        }

        if host.mod_screen() == Some(MOD_ID) {
            host.mod_screen_close(MOD_ID);
        } else {
            let _ = host.mod_screen_open(MOD_ID);
        }
    }

    fn mouse_button_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut MouseButtonPreEvent,
    ) -> mod_api::Flow {
        if !host.playing() || !(event.button == 0 || event.button == 1) {
            return mod_api::Flow::Continue;
        }

        let active_tool = self
            .editor
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .active_tool;
        if active_tool == core::ActiveTool::Elevation {
            if !event.pressed {
                return mod_api::Flow::Cancel;
            }
            if let Some((_, hit)) = host.view_hit() {
                let dimension = "minecraft:overworld";
                let radius = *self.radius.lock().unwrap_or_else(|p| p.into_inner());
                let mode = if event.button == 1 { "lower" } else { "raise" };
                *self.lower.lock().unwrap_or_else(|p| p.into_inner()) = mode == "lower";
                let command = format!(
                    "/axiom_horizon_elevate {} {} {} {} {}",
                    dimension, hit.block_x, hit.block_z, radius, mode
                );
                if let Err(error) = host.send_chat(&command) {
                    let _ =
                        host.show_action_bar(Text::literal(format!("Elevation failed: {error}")));
                }
            }
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }
        if active_tool != core::ActiveTool::Selection {
            return mod_api::Flow::Continue;
        }

        if event.pressed {
            if let Some((_, hit)) = host.view_hit() {
                let pos = core::BlockPos::new(hit.block_x, hit.block_y, hit.block_z);
                let mut editor = self
                    .editor
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let point = if event.button == 0 {
                    editor.set_first_corner(pos);
                    "First"
                } else {
                    editor.set_second_corner(pos);
                    "Second"
                };
                let message = format!("Selection {point} corner: {}, {}, {}", pos.x, pos.y, pos.z);
                let _ = host.show_action_bar(Text::literal(message));
            }
        }
        event.cancelled = true;
        mod_api::Flow::Cancel
    }

    fn player_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerCommandEvent<'_>,
    ) -> mod_api::Flow {
        let Some(args) = event.command.strip_prefix("axiom_horizon_elevate ") else {
            return mod_api::Flow::Continue;
        };
        event.cancelled = true;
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
            let radius: i32 = fields
                .next()
                .ok_or("missing radius")?
                .parse()
                .map_err(|_| "invalid radius")?;
            let mode = fields.next().ok_or("missing mode")?;
            if fields.next().is_some()
                || !(1..=32).contains(&radius)
                || !matches!(mode, "raise" | "lower")
            {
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
                let elevation_mode = if mode == "raise" {
                    core::ElevationMode::Raise
                } else {
                    core::ElevationMode::Lower
                };
                if core::apply_elevation(
                    elevation_mode,
                    height,
                    height,
                    1.0,
                    distance,
                    radius as f32,
                    core::Falloff::Smooth,
                ) == height
                {
                    continue;
                }
                let offset = index * 2;
                if data.blocks.len() < offset + 2 {
                    return Err("incomplete surface read".into());
                }
                let (y, state_index) = if mode == "raise" {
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

    fn render_level_stage(&self, _: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        if !matches!(&event.stage, RenderLevelStage::AfterLevel) {
            return;
        }

        let editor = self
            .editor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(bounds) = editor.selection() else {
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
        let lines: Vec<_> = edges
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
            .collect();
        let _ = event.draw.lines(&lines);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() != Some(MOD_ID) {
            return;
        }

        let editor = self
            .editor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ui::draw_editor(
            event.draw,
            editor.active_tool,
            *self.radius.lock().unwrap_or_else(|p| p.into_inner()),
            *self.lower.lock().unwrap_or_else(|p| p.into_inner()),
        );
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        if host.mod_screen() != Some(MOD_ID) || event.button != 0 {
            return mod_api::Flow::Continue;
        }

        let mut editor = self
            .editor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(action) = ui::tool_at(event.screen.mouse, event.screen.rect, editor.active_tool)
        {
            match action {
                ui::UiAction::Tool(tool) => editor.active_tool = tool,
                ui::UiAction::Radius(delta) => {
                    let mut radius = self.radius.lock().unwrap_or_else(|p| p.into_inner());
                    *radius = ((*radius as i32 + delta).clamp(1, 32)) as u32;
                }
            }
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }

        mod_api::Flow::Continue
    }
}
