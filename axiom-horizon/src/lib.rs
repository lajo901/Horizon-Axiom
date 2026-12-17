pub mod core;
mod ui;

use mod_api::{
    self, ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration,
    MouseButtonPreEvent, Registrar, RegistrationContext, RenderLevelStage, RenderLevelStageEvent,
    ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent, Text, WorldDepth, WorldLine,
};
use std::sync::Mutex;

const MOD_ID: &str = "axiom_horizon";
const OPEN_EDITOR: &str = "open_editor";

#[derive(Default)]
struct Mod {
    editor: Mutex<core::EditorState>,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        registrar.register_key_mapping(
            KeyRegistration::new(OPEN_EDITOR, "key.keyboard.m")
                .label("key.axiom_horizon.open_editor")
                .context(KeyConflictContext::InGame),
        );
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.consume_click(MOD_ID, OPEN_EDITOR) {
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
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .active_tool;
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
        ui::draw_editor(event.draw, editor.active_tool);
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
        if let Some(tool) = ui::tool_at(event.screen.mouse, event.screen.rect, event.screen.id) {
            editor.active_tool = tool;
            event.cancelled = true;
            return mod_api::Flow::Cancel;
        }

        mod_api::Flow::Continue
    }
}
