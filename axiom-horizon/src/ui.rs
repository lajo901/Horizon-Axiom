use crate::core::ActiveTool;
use mod_api::DrawContext;

const PANEL: [f32; 4] = [22.0, 22.0, 420.0, 252.0];
const TOOLS: [(ActiveTool, &str); 4] = [
    (ActiveTool::Elevation, "Elevation"),
    (ActiveTool::Selection, "Selection"),
    (ActiveTool::Fill, "Fill"),
    (ActiveTool::Painter, "Painter"),
];

pub fn draw_editor(draw: &mut dyn DrawContext, active_tool: ActiveTool) {
    draw.fill(PANEL, 0xF20D131B);
    draw.fill([PANEL[0], PANEL[1], PANEL[2], 30.0], 0xFF192635);
    draw.text(
        "Axiom Horizon",
        [PANEL[0] + 12.0, PANEL[1] + 10.0],
        0xFFFFFFFF,
        true,
    );
    draw.text(
        "Terrain editor",
        [PANEL[0] + 12.0, PANEL[1] + 43.0],
        0xFF92A9BA,
        false,
    );

    for (index, (tool, label)) in TOOLS.iter().enumerate() {
        let rect = tool_rect(index);
        draw.fill(
            rect,
            if *tool == active_tool {
                0xFF287A83
            } else {
                0xFF202B36
            },
        );
        draw.text(label, [rect[0] + 10.0, rect[1] + 7.0], 0xFFFFFFFF, false);
    }

    draw.fill([PANEL[0] + 140.0, PANEL[1] + 58.0, 1.0, 154.0], 0xFF344454);
    draw.text(
        tool_title(active_tool),
        [PANEL[0] + 158.0, PANEL[1] + 64.0],
        0xFFFFFFFF,
        true,
    );
    draw.text(
        "Core algorithms are being built first.",
        [PANEL[0] + 158.0, PANEL[1] + 89.0],
        0xFFB5C1CB,
        false,
    );
    draw.text(
        "Changes will preview before they reach the world.",
        [PANEL[0] + 158.0, PANEL[1] + 108.0],
        0xFFB5C1CB,
        false,
    );
    draw.text(
        "Press Escape to close",
        [PANEL[0] + 12.0, PANEL[1] + 226.0],
        0xFF92A9BA,
        false,
    );
}

pub fn tool_at(mouse: [f32; 2], _screen_rect: [f32; 4], screen_id: &str) -> Option<ActiveTool> {
    if screen_id != "mod" || mouse[0] < PANEL[0] || mouse[0] > PANEL[0] + 126.0 {
        return None;
    }

    TOOLS.iter().enumerate().find_map(|(index, (tool, _))| {
        let rect = tool_rect(index);
        (mouse[1] >= rect[1] && mouse[1] <= rect[1] + rect[3]).then_some(*tool)
    })
}

fn tool_rect(index: usize) -> [f32; 4] {
    [
        PANEL[0] + 10.0,
        PANEL[1] + 58.0 + index as f32 * 34.0,
        120.0,
        28.0,
    ]
}

fn tool_title(tool: ActiveTool) -> &'static str {
    match tool {
        ActiveTool::Elevation => "Raise / Lower / Flatten",
        ActiveTool::Selection => "Region selection",
        ActiveTool::Fill => "Fill selection",
        ActiveTool::Painter => "Surface painter",
    }
}
