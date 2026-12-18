use crate::core::{ActiveTool, TOOL_CATALOG, ToolCategory};
use mod_api::DrawContext;

const BG: u32 = 0xFF101419;
const HEADER: u32 = 0xFF24384B;
const WIDGET: u32 = 0xFF26313C;
const TEXT: u32 = 0xFFE0E7ED;

#[derive(Clone, Copy, Default)]
pub struct PanelState {
    pub selected_tab: u8,
    pub collapsed: u8,
    pub elevation_menu_open: bool,
    pub left_scroll: f32,
    pub right_scroll: f32,
}

impl PanelState {
    pub fn toggle(&mut self, section: u8) {
        self.collapsed ^= 1 << section;
    }

    fn is_collapsed(self, section: u8) -> bool {
        self.collapsed & (1 << section) != 0
    }
}

pub fn panel_widths(width: f32) -> (f32, f32) {
    let left = (width * 0.22).clamp(132.0, 260.0);
    let right = (width * 0.22).clamp(132.0, 260.0);
    (left.min(width * 0.38), right.min(width * 0.38))
}

pub fn draw_editor(
    draw: &mut dyn DrawContext,
    active: ActiveTool,
    radius: u32,
    mode: crate::core::ElevationMode,
    sizes: Option<(f32, f32)>,
    panel_state: PanelState,
    target: Option<[i32; 3]>,
    mouse: [f32; 2],
) {
    let [width, height] = draw.size();
    let (default_left, default_right) = panel_widths(width);
    let (left_w, right_w) = sizes.unwrap_or((default_left, default_right));
    draw.fill([0.0, 0.0, left_w, height], BG);
    draw.fill([0.0, 0.0, left_w, 34.0], HEADER);
    draw.text("AXIOM HORIZON", [12.0, 11.0], 0xFFFFFFFF, true);
    draw.fill([0.0, 34.0, left_w, 1.0], 0xFF080A0D);
    draw.text("Tools", [12.0, 40.0], 0xFFB8C7D8, true);

    let _ = draw.push_clip([0.0, 52.0, left_w, (height - 52.0).max(0.0)]);
    let _ = draw.push_translation();
    let _ = draw.translate([0.0, -panel_state.left_scroll]);

    let cell = ((left_w - 20.0) / 6.0 - 2.0).min(28.0);
    let grid_x = 8.0;
    let grid_y = 56.0;
    for (i, definition) in TOOL_CATALOG.iter().enumerate() {
        let col = i % 6;
        let row = i / 6;
        let x = grid_x + col as f32 * (cell + 2.0);
        let y = grid_y + row as f32 * (cell + 2.0);
        draw.fill(
            [x, y, cell, cell],
            if definition.id == active {
                0xFF3979B9
            } else if definition.implemented {
                HEADER
            } else {
                0xFF1C242D
            },
        );
        draw_icon(
            draw,
            definition.id,
            x + cell * 0.18,
            y + cell * 0.18,
            cell * 0.64,
        );
        if definition.implemented {
            draw.fill([x + cell - 4.0, y + 2.0, 2.0, 2.0], 0xFF65DCA4);
        }
    }

    let options_y = grid_y + 6.0 * (cell + 2.0) + 10.0;
    draw.fill([0.0, options_y, left_w, 24.0], HEADER);
    draw.text("Tool Options", [12.0, options_y + 7.0], 0xFFFFFFFF, true);
    draw.text(
        active.definition().name,
        [12.0, options_y + 36.0],
        TEXT,
        true,
    );
    if active == ActiveTool::Elevation {
        draw.text("Mode", [12.0, options_y + 67.0], 0xFFAAB7C3, false);
        draw.fill([8.0, options_y + 84.0, left_w - 16.0, 30.0], WIDGET);
        draw.text(
            &format!("{}  v", mode.label()),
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
            &format!("LMB Apply {}", mode.label()),
            [12.0, options_y + 186.0],
            TEXT,
            false,
        );
        draw.text("RMB drag to look", [12.0, options_y + 208.0], TEXT, false);
        if panel_state.elevation_menu_open {
            let choices = [
                crate::core::ElevationMode::Raise,
                crate::core::ElevationMode::Lower,
                crate::core::ElevationMode::Flatten,
                crate::core::ElevationMode::FlattenUp,
                crate::core::ElevationMode::FlattenDown,
            ];
            draw.fill([8.0, options_y + 114.0, left_w - 16.0, 105.0], 0xFF20272F);
            for (index, choice) in choices.into_iter().enumerate() {
                let row_y = options_y + 114.0 + index as f32 * 21.0;
                if choice == mode {
                    draw.fill([10.0, row_y, left_w - 20.0, 21.0], 0xFF3979B9);
                }
                draw.text(choice.label(), [18.0, row_y + 5.0], TEXT, false);
            }
        }
    } else if active == ActiveTool::Painter {
        draw.text("Surface Painter", [12.0, options_y + 68.0], TEXT, true);
        draw.text(
            "LMB Paint with held block",
            [12.0, options_y + 100.0],
            0xFF65DCA4,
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
            "Circular surface footprint",
            [12.0, options_y + 186.0],
            TEXT,
            false,
        );
        draw.text("RMB drag to look", [12.0, options_y + 208.0], TEXT, false);
    } else if active == ActiveTool::Selection {
        draw.text("Select two corners", [12.0, options_y + 68.0], TEXT, true);
        draw.text(
            "LMB first corner",
            [12.0, options_y + 100.0],
            0xFFAAB7C3,
            false,
        );
        draw.text(
            "LMB second; third restarts",
            [12.0, options_y + 122.0],
            0xFFAAB7C3,
            false,
        );
        draw.text(
            "Enter  Confirm / clear",
            [12.0, options_y + 158.0],
            0xFF65DCA4,
            false,
        );
        draw.text(
            "Backspace  Cancel selection",
            [12.0, options_y + 180.0],
            0xFF65DCA4,
            false,
        );
        draw.text(
            "F  Fill with held block",
            [12.0, options_y + 202.0],
            0xFF65DCA4,
            false,
        );
        draw.text("RMB drag to look", [12.0, options_y + 224.0], TEXT, false);
    } else {
        draw.text(
            "Tool work is pending",
            [12.0, options_y + 68.0],
            0xFFFFC76A,
            false,
        );
    }
    let _ = draw.pop_translation();
    let _ = draw.pop_clip();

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
    let tab_w = (right_w - 16.0) * 0.5;
    for (i, name) in ["Clipboard", "Target Info"].iter().enumerate() {
        let x = right_x + 8.0 + i as f32 * tab_w;
        draw.fill(
            [x, 4.0, tab_w - 2.0, 26.0],
            if panel_state.selected_tab as usize == i {
                0xFF3979B9
            } else {
                HEADER
            },
        );
        draw.text(name, [x + 7.0, 11.0], 0xFFFFFFFF, true);
    }
    let _ = draw.push_clip([right_x, 34.0, right_w, (height - 34.0).max(0.0)]);
    let _ = draw.push_translation();
    let _ = draw.translate([0.0, -panel_state.right_scroll]);
    let sections = [
        "Clipboard",
        "Palette",
        "Active Block",
        "History",
        "World Properties",
    ];
    let heights = [82.0, 68.0, 62.0, 60.0, 118.0];
    let mut y = 42.0;
    for (index, (name, content_h)) in sections.iter().zip(heights).enumerate() {
        let collapsed = panel_state.is_collapsed(index as u8);
        section(draw, right_x, y, right_w, name, collapsed);
        y += 22.0;
        if !collapsed {
            draw_section_content(
                draw,
                right_x,
                y,
                right_w,
                index,
                panel_state.selected_tab,
                target,
            );
            y += content_h;
        }
    }
    let _ = draw.pop_translation();
    let _ = draw.pop_clip();
    draw.fill([left_w - 2.0, 0.0, 4.0, height], 0xFF34424E);
    draw.fill([right_x - 2.0, 0.0, 4.0, height], 0xFF34424E);
    if (mouse[0] - left_w).abs() <= 4.0 || (mouse[0] - right_x).abs() <= 4.0 {
        draw.text("↔", [mouse[0] - 5.0, mouse[1] - 7.0], 0xFFFFFFFF, true);
    }
}

fn section(draw: &mut dyn DrawContext, x: f32, y: f32, width: f32, label: &str, collapsed: bool) {
    draw.fill([x, y, width, 22.0], HEADER);
    draw.text(
        &format!("{} {label}", if collapsed { "▸" } else { "▾" }),
        [x + 10.0, y + 6.0],
        0xFFFFFFFF,
        true,
    );
}

fn draw_section_content(
    draw: &mut dyn DrawContext,
    x: f32,
    y: f32,
    width: f32,
    index: usize,
    tab: u8,
    target: Option<[i32; 3]>,
) {
    match index {
        0 if tab == 0 => {
            draw.fill([x + 8.0, y + 2.0, width - 16.0, 42.0], HEADER);
            draw.text("Empty", [x + 20.0, y + 16.0], TEXT, true);
            draw.text(
                "Ctrl+C to copy selection",
                [x + 10.0, y + 50.0],
                0xFF87919B,
                false,
            );
        }
        0 => {
            if let Some([bx, by, bz]) = target {
                draw.text(
                    &format!("Block: {bx}, {by}, {bz}"),
                    [x + 10.0, y + 10.0],
                    0xFFB8C7D8,
                    false,
                );
            } else {
                draw.text(
                    "No target under cursor",
                    [x + 10.0, y + 10.0],
                    0xFFB8C7D8,
                    false,
                );
                draw.text(
                    "Move the crosshair over a block",
                    [x + 10.0, y + 30.0],
                    0xFF87919B,
                    false,
                );
            }
        }
        1 => {
            draw.text("Recently Used", [x + 10.0, y + 4.0], 0xFF87919B, false);
            for i in 0..6 {
                draw.fill(
                    [x + 10.0 + i as f32 * 28.0, y + 24.0, 22.0, 22.0],
                    [0xFF586472, 0xFF777064, 0xFF4D7251][i % 3],
                );
            }
        }
        2 => {
            draw.text("No block selected", [x + 10.0, y + 8.0], TEXT, false);
        }
        3 => {
            draw.text(
                "Fill, Painter, and Elevation edits",
                [x + 10.0, y + 8.0],
                0xFFB8C7D8,
                false,
            );
            draw.text("Ctrl+Z Undo", [x + 10.0, y + 29.0], TEXT, false);
            draw.text("Ctrl+Y Redo", [x + 10.0, y + 47.0], TEXT, false);
        }
        4 => {
            for (i, label) in ["Time", "Weather", "Player", "Blocks"].iter().enumerate() {
                let row_y = y + i as f32 * 27.0;
                draw.fill([x + 8.0, row_y, width - 16.0, 23.0], HEADER);
                draw.text(&format!("▸ {label}"), [x + 16.0, row_y + 6.0], TEXT, false);
            }
        }
        _ => {}
    }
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
        _ => match tool.definition().category {
            ToolCategory::Selection => {
                draw.fill([x + s * 0.12, y + s * 0.12, s * 0.76, t], c);
                draw.fill([x + s * 0.12, y + s * 0.76, s * 0.76, t], c);
                draw.fill([x + s * 0.12, y + s * 0.12, t, s * 0.76], c);
                draw.fill([x + s * 0.76, y + s * 0.12, t, s * 0.76], c);
            }
            ToolCategory::Terrain => {
                draw.quad(
                    [
                        [x + s * 0.08, y + s * 0.74],
                        [x + s * 0.35, y + s * 0.27],
                        [x + s * 0.54, y + s * 0.56],
                        [x + s * 0.42, y + s * 0.74],
                    ],
                    c,
                );
                draw.quad(
                    [
                        [x + s * 0.38, y + s * 0.74],
                        [x + s * 0.7, y + s * 0.12],
                        [x + s * 0.93, y + s * 0.74],
                        [x + s * 0.8, y + s * 0.74],
                    ],
                    c,
                );
            }
            ToolCategory::Painting => {
                draw.quad(
                    [
                        [x + s * 0.12, y + s * 0.63],
                        [x + s * 0.65, y + s * 0.1],
                        [x + s * 0.85, y + s * 0.3],
                        [x + s * 0.32, y + s * 0.83],
                    ],
                    c,
                );
                draw.fill([x + s * 0.12, y + s * 0.83, s * 0.76, t], c);
            }
            ToolCategory::Construction => {
                draw.quad(
                    [
                        [x + s * 0.13, y + s * 0.3],
                        [x + s * 0.5, y + s * 0.1],
                        [x + s * 0.87, y + s * 0.3],
                        [x + s * 0.5, y + s * 0.5],
                    ],
                    c,
                );
                draw.fill([x + s * 0.13, y + s * 0.34, t, s * 0.4], c);
                draw.fill([x + s * 0.85, y + s * 0.34, t, s * 0.4], c);
                draw.fill([x + s * 0.13, y + s * 0.72, s * 0.76, t], c);
            }
            ToolCategory::Utility => {
                draw.fill([x + s * 0.1, y + s * 0.18, s * 0.8, t], c);
                draw.fill([x + s * 0.1, y + s * 0.46, s * 0.56, t], c);
                draw.fill([x + s * 0.1, y + s * 0.74, s * 0.8, t], c);
            }
        },
    }
}

pub fn tool_at(
    mouse: [f32; 2],
    active: ActiveTool,
    width: f32,
    radius: u32,
    sizes: Option<(f32, f32)>,
    panel_state: PanelState,
) -> Option<UiAction> {
    let (left_w, _) = sizes.unwrap_or_else(|| panel_widths(width));
    let cell = ((left_w - 20.0) / 6.0 - 2.0).min(28.0);
    let gx = mouse[0] - 8.0;
    let mut mouse = mouse;
    mouse[1] += panel_state.left_scroll;
    let gy = mouse[1] - 56.0;
    if gx >= 0.0 && gy >= 0.0 {
        let col = (gx / (cell + 2.0)) as usize;
        let row = (gy / (cell + 2.0)) as usize;
        let index = row * 6 + col;
        if col < 6
            && index < TOOL_CATALOG.len()
            && gx % (cell + 2.0) < cell
            && gy % (cell + 2.0) < cell
        {
            return Some(UiAction::Tool(TOOL_CATALOG[index].id));
        }
    }
    let options_y = 56.0 + 6.0 * (cell + 2.0) + 10.0;
    let in_left_panel_control = (8.0..left_w - 8.0).contains(&mouse[0]);
    if active == ActiveTool::Elevation
        && in_left_panel_control
        && (options_y + 84.0..options_y + 114.0).contains(&mouse[1])
    {
        return Some(UiAction::ToggleElevationMenu);
    }
    if active == ActiveTool::Elevation
        && panel_state.elevation_menu_open
        && in_left_panel_control
        && (options_y + 114.0..options_y + 219.0).contains(&mouse[1])
    {
        let index = ((mouse[1] - options_y - 114.0) / 21.0).floor() as usize;
        let choices = [
            crate::core::ElevationMode::Raise,
            crate::core::ElevationMode::Lower,
            crate::core::ElevationMode::Flatten,
            crate::core::ElevationMode::FlattenUp,
            crate::core::ElevationMode::FlattenDown,
        ];
        return choices.get(index).copied().map(UiAction::SetElevationMode);
    }
    if matches!(active, ActiveTool::Elevation | ActiveTool::Painter)
        && (options_y + 144.0..options_y + 174.0).contains(&mouse[1])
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

pub fn right_action(
    mouse: [f32; 2],
    width: f32,
    sizes: Option<(f32, f32)>,
    state: PanelState,
) -> Option<UiAction> {
    let (_, right) = sizes.unwrap_or_else(|| panel_widths(width));
    let x = width - right;
    if mouse[1] <= 34.0 && mouse[0] >= x {
        let tab_w = (right - 16.0) * 0.5;
        let tab = ((mouse[0] - x - 8.0) / tab_w).floor() as u8;
        if tab < 2 {
            return Some(UiAction::RightTab(tab));
        }
    }
    let mut mouse = mouse;
    mouse[1] += state.right_scroll;
    let heights = [82.0, 68.0, 62.0, 60.0, 118.0];
    let mut y = 42.0;
    for (index, content_h) in heights.into_iter().enumerate() {
        if mouse[0] >= x && (y..y + 22.0).contains(&mouse[1]) {
            return Some(UiAction::ToggleSection(index as u8));
        }
        y += 22.0;
        if !state.is_collapsed(index as u8) {
            y += content_h;
        }
    }
    None
}

#[derive(Clone, Copy)]
pub enum UiAction {
    Tool(ActiveTool),
    Radius(i32),
    ToggleElevationMenu,
    SetElevationMode(crate::core::ElevationMode),
    RightTab(u8),
    ToggleSection(u8),
}
