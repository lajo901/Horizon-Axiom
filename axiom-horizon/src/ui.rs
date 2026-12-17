use crate::core::ActiveTool;
use mod_api::DrawContext;

const TOOLBAR: [ActiveTool; 4] = [
    ActiveTool::Selection,
    ActiveTool::Fill,
    ActiveTool::Painter,
    ActiveTool::Elevation,
];

pub fn draw_editor(draw: &mut dyn DrawContext, active: ActiveTool, radius: u32, lower: bool) {
    let [width, height] = draw.size();
    let panel_w = 292.0_f32.min(width - 24.0).max(220.0);
    let left = 20.0;
    let top = (height - 330.0).max(20.0);
    draw.fill([left, top, panel_w, 330.0], 0xEE101419);
    draw.fill([left, top, panel_w, 28.0], 0xFF24384B);
    draw.text("AXIOM HORIZON", [left + 12.0, top + 9.0], 0xFFFFFFFF, true);
    for (index, tool) in TOOLBAR.into_iter().enumerate() {
        let x = left + 8.0 + index as f32 * 68.0;
        let selected = tool == active;
        draw.fill(
            [x, top + 38.0, 62.0, 28.0],
            if selected { 0xFF3979B9 } else { 0xFF26313C },
        );
        draw.text(tool_name(tool), [x + 5.0, top + 47.0], 0xFFFFFFFF, false);
    }
    draw.text("Tool Options", [left + 12.0, top + 82.0], 0xFFB8C7D8, false);
    draw.fill([left + 8.0, top + 101.0, panel_w - 16.0, 1.0], 0xFF53606B);
    match active {
        ActiveTool::Elevation => {
            draw.text("Elevation", [left + 12.0, top + 118.0], 0xFFFFFFFF, true);
            draw.text("Mode", [left + 12.0, top + 148.0], 0xFFAAB7C3, false);
            draw.fill([left + 10.0, top + 163.0, panel_w - 20.0, 30.0], 0xFF26313C);
            draw.text(
                if lower { "Lower" } else { "Raise" },
                [left + 20.0, top + 172.0],
                0xFFFFFFFF,
                false,
            );
            draw.text(
                "Left click: Raise   Right click: Lower",
                [left + 12.0, top + 212.0],
                0xFFE0E7ED,
                false,
            );
            draw.text(
                "Brush radius",
                [left + 12.0, top + 246.0],
                0xFFAAB7C3,
                false,
            );
            draw.fill([left + 12.0, top + 264.0, 70.0, 30.0], 0xFF26313C);
            draw.text("-", [left + 42.0, top + 273.0], 0xFFFFFFFF, false);
            draw.fill([left + 86.0, top + 264.0, 70.0, 30.0], 0xFF26313C);
            draw.text(
                &radius.to_string(),
                [left + 109.0, top + 273.0],
                0xFFFFFFFF,
                false,
            );
            draw.fill([left + 162.0, top + 264.0, 70.0, 30.0], 0xFF26313C);
            draw.text("+", [left + 192.0, top + 273.0], 0xFFFFFFFF, false);
            draw.text(
                "Smooth falloff · one block per click",
                [left + 12.0, top + 308.0],
                0xFF9DAAB5,
                false,
            );
        }
        other => draw.text(
            tool_name(other),
            [left + 12.0, top + 122.0],
            0xFFFFFFFF,
            true,
        ),
    }
}

pub fn tool_at(mouse: [f32; 2], rect: [f32; 4], active: ActiveTool) -> Option<UiAction> {
    let left = (rect[2] - 292.0).min(20.0);
    let top = (rect[3] - 330.0).max(20.0);
    if mouse[0] < left || mouse[0] > left + 292.0 || mouse[1] < top || mouse[1] > top + 330.0 {
        return None;
    }
    if (top + 38.0..=top + 66.0).contains(&mouse[1]) {
        let index = ((mouse[0] - left - 8.0) / 68.0).floor() as usize;
        return TOOLBAR.get(index).copied().map(UiAction::Tool);
    }
    if active == ActiveTool::Elevation && (top + 264.0..=top + 294.0).contains(&mouse[1]) {
        return if (left + 8.0..left + 82.0).contains(&mouse[0]) {
            Some(UiAction::Radius(-1))
        } else if (left + 158.0..left + 234.0).contains(&mouse[0]) {
            Some(UiAction::Radius(1))
        } else {
            None
        };
    }
    None
}

#[derive(Clone, Copy)]
pub enum UiAction {
    Tool(ActiveTool),
    Radius(i32),
}

fn tool_name(tool: ActiveTool) -> &'static str {
    match tool {
        ActiveTool::Elevation => "Elevation",
        ActiveTool::Selection => "Select",
        ActiveTool::Fill => "Fill",
        ActiveTool::Painter => "Painter",
    }
}
