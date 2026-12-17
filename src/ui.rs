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
    let panel_w = 292.0_f32.min(width * 0.34).max(220.0);
    let left = 0.0;
    let top = 0.0;
    draw.fill([left, top, panel_w, height], 0xEE101419);
    draw.fill([left, top, panel_w, 34.0], 0xFF24384B);
    draw.text("AXIOM HORIZON", [left + 12.0, top + 11.0], 0xFFFFFFFF, true);
    for (index, tool) in TOOLBAR.into_iter().enumerate() {
        let x = left + 8.0 + index as f32 * 68.0;
        let selected = tool == active;
        draw.fill(
            [x, top + 44.0, 62.0, 28.0],
            if selected { 0xFF3979B9 } else { 0xFF26313C },
        );
        draw.text(tool_name(tool), [x + 5.0, top + 53.0], 0xFFFFFFFF, false);
    }
    draw.text("TOOL OPTIONS", [left + 12.0, top + 91.0], 0xFFB8C7D8, true);
    draw.fill([left + 8.0, top + 108.0, panel_w - 16.0, 1.0], 0xFF53606B);
    match active {
        ActiveTool::Elevation => {
            draw.text(
                "Elevation Brush",
                [left + 12.0, top + 125.0],
                0xFFFFFFFF,
                true,
            );
            draw.text("Mode", [left + 12.0, top + 157.0], 0xFFAAB7C3, false);
            draw.fill([left + 10.0, top + 173.0, panel_w - 20.0, 30.0], 0xFF26313C);
            draw.text(
                if lower { "Lower" } else { "Raise" },
                [left + 20.0, top + 182.0],
                0xFFFFFFFF,
                false,
            );
            draw.text(
                "LMB Raise   RMB Lower",
                [left + 12.0, top + 220.0],
                0xFFE0E7ED,
                false,
            );
            draw.text(
                "Brush radius",
                [left + 12.0, top + 250.0],
                0xFFAAB7C3,
                false,
            );
            draw.fill([left + 12.0, top + 269.0, 70.0, 30.0], 0xFF26313C);
            draw.text("-", [left + 42.0, top + 278.0], 0xFFFFFFFF, false);
            draw.fill([left + 86.0, top + 269.0, 70.0, 30.0], 0xFF26313C);
            draw.text(
                &radius.to_string(),
                [left + 109.0, top + 278.0],
                0xFFFFFFFF,
                false,
            );
            draw.fill([left + 162.0, top + 269.0, 70.0, 30.0], 0xFF26313C);
            draw.text("+", [left + 192.0, top + 278.0], 0xFFFFFFFF, false);
            draw.text(
                "Smooth falloff · one block per click",
                [left + 12.0, top + 318.0],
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
    let right_w = 238.0_f32.min(width * 0.30).max(190.0);
    let right = width - right_w;
    draw.fill([right, 0.0, right_w, height], 0xEE101419);
    draw.fill([right, 0.0, right_w, 34.0], 0xFF24384B);
    draw.text("WORLD EDITOR", [right + 12.0, 11.0], 0xFFFFFFFF, true);
    draw.text("Brush Preview", [right + 12.0, 54.0], 0xFFB8C7D8, true);
    draw.fill([right + 8.0, 75.0, right_w - 16.0, 1.0], 0xFF53606B);
    draw.text("Elevation", [right + 12.0, 92.0], 0xFFFFFFFF, false);
    draw.text(
        &format!("Radius: {radius} blocks"),
        [right + 12.0, 116.0],
        0xFFE0E7ED,
        false,
    );
    draw.text(
        if lower {
            "Preview: Lower"
        } else {
            "Preview: Raise"
        },
        [right + 12.0, 140.0],
        if lower { 0xFFFF887F } else { 0xFF60E8A5 },
        false,
    );
    draw.text(
        "Area follows crosshair",
        [right + 12.0, 164.0],
        0xFFAAB7C3,
        false,
    );
    draw.text(
        "Loaded columns only",
        [right + 12.0, 187.0],
        0xFFAAB7C3,
        false,
    );
    draw.fill([right + 8.0, 214.0, right_w - 16.0, 1.0], 0xFF53606B);
    draw.text("EDITOR CAMERA", [right + 12.0, 232.0], 0xFFB8C7D8, true);
    draw.text("WASD  Move", [right + 12.0, 260.0], 0xFFE0E7ED, false);
    draw.text(
        "Space / Shift  Up / Down",
        [right + 12.0, 284.0],
        0xFFE0E7ED,
        false,
    );
    draw.text(
        "Middle drag  Look",
        [right + 12.0, 308.0],
        0xFFE0E7ED,
        false,
    );
    draw.text(
        "Esc  Finish and return",
        [right + 12.0, 332.0],
        0xFFE0E7ED,
        false,
    );
}

pub fn tool_at(mouse: [f32; 2], active: ActiveTool) -> Option<UiAction> {
    let left = 0.0;
    let top = 0.0;
    if mouse[0] < left || mouse[0] > left + 292.0 || mouse[1] < top || mouse[1] > top + 330.0 {
        return None;
    }
    if (top + 44.0..=top + 72.0).contains(&mouse[1]) {
        let index = ((mouse[0] - left - 8.0) / 68.0).floor() as usize;
        return TOOLBAR.get(index).copied().map(UiAction::Tool);
    }
    if active == ActiveTool::Elevation && (top + 269.0..=top + 299.0).contains(&mouse[1]) {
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

pub fn panel_contains(mouse: [f32; 2], rect: [f32; 4]) -> bool {
    let left_w = 292.0_f32.min(rect[2] * 0.34).max(220.0);
    let right_w = 238.0_f32.min(rect[2] * 0.30).max(190.0);
    mouse[0] >= 0.0 && mouse[0] <= left_w || mouse[0] >= rect[2] - right_w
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
