use crate::core::ActiveTool;
use mod_api::DrawContext;

const TOOLS: [ActiveTool; 4] = [
    ActiveTool::Selection,
    ActiveTool::Fill,
    ActiveTool::Painter,
    ActiveTool::Elevation,
];
const BG: u32 = 0xFF101419;
const HEADER: u32 = 0xFF24384B;
const WIDGET: u32 = 0xFF26313C;
const TEXT: u32 = 0xFFE0E7ED;

pub fn panel_widths(width: f32) -> (f32, f32) {
    let left = (width * 0.22).clamp(176.0, 260.0);
    let right = (width * 0.22).clamp(176.0, 260.0);
    (left.min(width * 0.38), right.min(width * 0.38))
}

pub fn draw_editor(
    draw: &mut dyn DrawContext,
    active: ActiveTool,
    radius: u32,
    lower: bool,
    sizes: Option<(f32, f32)>,
) {
    let [width, height] = draw.size();
    let (default_left, default_right) = panel_widths(width);
    let (left_w, right_w) = sizes.unwrap_or((default_left, default_right));
    draw.fill([0.0, 0.0, left_w, height], BG);
    draw.fill([0.0, 0.0, left_w, 34.0], HEADER);
    draw.text("AXIOM HORIZON", [12.0, 11.0], 0xFFFFFFFF, true);
    draw.fill([0.0, 34.0, left_w, 1.0], 0xFF080A0D);
    draw.text("Tools", [12.0, 40.0], 0xFFB8C7D8, true);

    let cell = ((left_w - 20.0) / 4.0).min(40.0);
    let grid_x = 8.0;
    let grid_y = 56.0;
    for (i, tool) in TOOLS.iter().enumerate() {
        let col = i;
        let row = 0;
        let x = grid_x + col as f32 * (cell + 2.0);
        let y = grid_y + row as f32 * (cell + 2.0);
        draw.fill(
            [x, y, cell, cell],
            if *tool == active { 0xFF3979B9 } else { HEADER },
        );
        draw_icon(draw, *tool, x + cell * 0.18, y + cell * 0.18, cell * 0.64);
    }

    let options_y = grid_y + cell + 10.0;
    draw.fill([0.0, options_y, left_w, 24.0], HEADER);
    draw.text("Tool Options", [12.0, options_y + 7.0], 0xFFFFFFFF, true);
    draw.text(tool_name(active), [12.0, options_y + 36.0], TEXT, true);
    if active == ActiveTool::Elevation {
        draw.text("Mode", [12.0, options_y + 67.0], 0xFFAAB7C3, false);
        draw.fill([8.0, options_y + 84.0, left_w - 16.0, 30.0], WIDGET);
        draw.text(
            if lower { "Lower  v" } else { "Raise  v" },
            [18.0, options_y + 93.0],
            TEXT,
            false,
        );
        draw.text("Brush Radius", [12.0, options_y + 126.0], 0xFFAAB7C3, false);
        let button_w = (left_w - 28.0) / 3.0;
        for (i, label) in ["−", &radius.to_string(), "+"].iter().enumerate() {
            let x = 8.0 + i as f32 * (button_w + 6.0);
            draw.fill([x, options_y + 144.0, button_w, 30.0], WIDGET);
            draw.text(
                label,
                [x + button_w * 0.5 - 4.0, options_y + 153.0],
                TEXT,
                false,
            );
        }
        draw.text(
            "LMB Raise   RMB Lower",
            [12.0, options_y + 186.0],
            TEXT,
            false,
        );
    }

    let right_x = width - right_w;
    draw.fill([left_w, 0.0, width - left_w - right_w, 34.0], 0xFF171C22);
    let mut menu_x = left_w + 10.0;
    for label in [
        "File",
        "Edit",
        "Select",
        "View",
        "Operations",
        "Tool Masks",
        "Window",
        "Help",
    ] {
        draw.text(label, [menu_x, 11.0], 0xFFE0E7ED, false);
        menu_x += draw.text_width(label) + 13.0;
    }
    draw.fill([right_x, 0.0, right_w, height], BG);
    draw.fill([right_x, 0.0, right_w, 34.0], HEADER);
    draw.text(
        "Clipboard   Target Info",
        [right_x + 10.0, 11.0],
        0xFFFFFFFF,
        true,
    );
    section(draw, right_x, 42.0, right_w, "Clipboard");
    draw.fill([right_x + 8.0, 67.0, right_w - 16.0, 48.0], HEADER);
    draw.text("Empty", [right_x + 20.0, 83.0], TEXT, true);
    draw.text(
        "Ctrl+C to copy selection",
        [right_x + 10.0, 122.0],
        0xFF87919B,
        false,
    );
    section(draw, right_x, 145.0, right_w, "Palette");
    draw.text("Recently Used", [right_x + 10.0, 172.0], 0xFF87919B, false);
    for i in 0..6 {
        draw.fill(
            [right_x + 10.0 + i as f32 * 28.0, 190.0, 22.0, 22.0],
            [0xFF586472, 0xFF777064, 0xFF4D7251][i % 3],
        );
    }
    section(draw, right_x, 223.0, right_w, "Active Block");
    draw.fill([right_x + 10.0, 250.0, 22.0, 22.0], 0xFF777064);
    draw.text("Stone Bricks", [right_x + 38.0, 252.0], TEXT, false);
    draw.text(
        "minecraft:stone_bricks",
        [right_x + 38.0, 267.0],
        0xFF87919B,
        false,
    );
    section(draw, right_x, 294.0, right_w, "History");
    draw.text(
        "History is not being saved",
        [right_x + 10.0, 322.0],
        0xFFB8C7D8,
        false,
    );
    draw.text("(1) Elevation Tool", [right_x + 10.0, 344.0], TEXT, false);
    section(draw, right_x, 374.0, right_w, "World Properties");
    for (i, label) in ["Time", "Weather", "Player", "Blocks"].iter().enumerate() {
        let y = 402.0 + i as f32 * 27.0;
        draw.fill([right_x + 8.0, y, right_w - 16.0, 23.0], HEADER);
        draw.text(
            &format!("▸ {label}"),
            [right_x + 16.0, y + 6.0],
            TEXT,
            false,
        );
    }
    draw.fill([left_w - 2.0, 0.0, 4.0, height], 0xFF34424E);
    draw.fill([right_x - 2.0, 0.0, 4.0, height], 0xFF34424E);
}

fn section(draw: &mut dyn DrawContext, x: f32, y: f32, width: f32, label: &str) {
    draw.fill([x, y, width, 22.0], HEADER);
    draw.text(&format!("▾ {label}"), [x + 10.0, y + 6.0], 0xFFFFFFFF, true);
}

fn draw_icon(draw: &mut dyn DrawContext, tool: ActiveTool, x: f32, y: f32, s: f32) {
    let c = 0xFFE5EDF5;
    let t = (s * 0.13).max(1.5);
    match tool {
        ActiveTool::Selection => {
            draw.fill([x + s * 0.12, y + s * 0.08, t, s * 0.8], c);
            draw.fill([x + s * 0.12, y + s * 0.08, s * 0.65, t], c);
            draw.fill([x + s * 0.12, y + s * 0.76, s * 0.65, t], c);
            draw.fill([x + s * 0.72, y + s * 0.08, t, s * 0.8], c);
        }
        ActiveTool::Fill => {
            draw.quad(
                [
                    [x + s * 0.18, y + s * 0.2],
                    [x + s * 0.6, y + s * 0.08],
                    [x + s * 0.82, y + s * 0.56],
                    [x + s * 0.4, y + s * 0.72],
                ],
                c,
            );
            draw.fill([x + s * 0.22, y + s * 0.76, s * 0.62, t], c);
        }
        ActiveTool::Painter => {
            draw.fill([x + s * 0.15, y + s * 0.58, s * 0.68, s * 0.23], c);
            draw.quad(
                [
                    [x + s * 0.2, y + s * 0.48],
                    [x + s * 0.63, y + s * 0.08],
                    [x + s * 0.8, y + s * 0.25],
                    [x + s * 0.37, y + s * 0.65],
                ],
                c,
            );
        }
        ActiveTool::Elevation => {
            draw.fill([x + s * 0.12, y + s * 0.69, s * 0.76, t], c);
            draw.quad(
                [
                    [x + s * 0.5, y + s * 0.08],
                    [x + s * 0.18, y + s * 0.46],
                    [x + s * 0.4, y + s * 0.46],
                    [x + s * 0.4, y + s * 0.65],
                ],
                c,
            );
            draw.quad(
                [
                    [x + s * 0.5, y + s * 0.08],
                    [x + s * 0.82, y + s * 0.46],
                    [x + s * 0.6, y + s * 0.46],
                    [x + s * 0.6, y + s * 0.65],
                ],
                c,
            );
        }
    }
}

pub fn tool_at(
    mouse: [f32; 2],
    active: ActiveTool,
    width: f32,
    radius: u32,
    sizes: Option<(f32, f32)>,
) -> Option<UiAction> {
    let (left_w, _) = sizes.unwrap_or_else(|| panel_widths(width));
    let cell = ((left_w - 20.0) / 4.0).min(40.0);
    let gx = mouse[0] - 8.0;
    let gy = mouse[1] - 56.0;
    if gx >= 0.0 && gy >= 0.0 {
        let col = (gx / (cell + 2.0)) as usize;
        let row = (gy / (cell + 2.0)) as usize;
        if col < 4 && row == 0 && gx % (cell + 2.0) < cell && gy % (cell + 2.0) < cell {
            return TOOLS.get(col).copied().map(UiAction::Tool);
        }
    }
    let options_y = 56.0 + cell + 10.0 + 24.0;
    if active == ActiveTool::Elevation && (options_y + 84.0..options_y + 114.0).contains(&mouse[1])
    {
        return Some(UiAction::Mode);
    }
    if active == ActiveTool::Elevation && (options_y + 144.0..options_y + 174.0).contains(&mouse[1])
    {
        let bw = (left_w - 28.0) / 3.0;
        let index = ((mouse[0] - 8.0) / (bw + 6.0)).floor() as usize;
        return match index {
            0 => Some(UiAction::Radius(-1)),
            1 => Some(UiAction::Radius(0)),
            2 => Some(UiAction::Radius(1)),
            _ => None,
        };
    }
    let _ = radius;
    None
}

pub fn panel_contains(mouse: [f32; 2], width: f32, sizes: Option<(f32, f32)>) -> bool {
    let (left, right) = sizes.unwrap_or_else(|| panel_widths(width));
    mouse[0] <= left || mouse[0] >= width - right
}

#[derive(Clone, Copy)]
pub enum UiAction {
    Tool(ActiveTool),
    Radius(i32),
    Mode,
}

fn tool_name(tool: ActiveTool) -> &'static str {
    match tool {
        ActiveTool::Elevation => "Elevation",
        ActiveTool::Selection => "Select",
        ActiveTool::Fill => "Fill",
        ActiveTool::Painter => "Painter",
    }
}
