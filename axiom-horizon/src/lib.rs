pub mod core;
mod ui;

use mod_api::{
    self, ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration, Registrar,
    RegistrationContext, ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent,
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
