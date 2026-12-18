use super::{BlockPos, Selection, SelectionBounds};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActiveTool {
    #[default]
    Elevation,
    Selection,
    Painter,
    FluidBall,
    ScriptBrush,
    BiomePainter,
    BoxSelect,
    Clentaminator,
    Distort,
    Extrude,
    Flatten,
    Floodfill,
    FreehandDraw,
    FreehandSelect,
    GradientPainter,
    LassoSelect,
    MagicSelect,
    Melt,
    NoisePainter,
    Path,
    Rock,
    Roughen,
    Blend,
    Ruler,
    Annotation,
    SculptDraw,
    Modelling,
    Shape,
    Shatter,
    Slope,
    Smooth,
    Stamp,
    Text,
    Weld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolCategory {
    Selection,
    Terrain,
    Painting,
    Construction,
    Utility,
}

#[derive(Clone, Copy, Debug)]
pub struct ToolDefinition {
    pub id: ActiveTool,
    pub name: &'static str,
    pub category: ToolCategory,
    pub implemented: bool,
}

pub const TOOL_CATALOG: [ToolDefinition; 34] = [
    tool(
        ActiveTool::FluidBall,
        "Fluid Ball",
        ToolCategory::Painting,
        false,
    ),
    tool(
        ActiveTool::ScriptBrush,
        "Script Brush",
        ToolCategory::Painting,
        false,
    ),
    tool(
        ActiveTool::BiomePainter,
        "Biome Painter",
        ToolCategory::Painting,
        false,
    ),
    tool(
        ActiveTool::BoxSelect,
        "Box Select",
        ToolCategory::Selection,
        false,
    ),
    tool(
        ActiveTool::Clentaminator,
        "Clentaminator",
        ToolCategory::Painting,
        false,
    ),
    tool(ActiveTool::Distort, "Distort", ToolCategory::Terrain, false),
    tool(
        ActiveTool::Elevation,
        "Elevation",
        ToolCategory::Terrain,
        true,
    ),
    tool(
        ActiveTool::Extrude,
        "Extrude",
        ToolCategory::Construction,
        false,
    ),
    tool(ActiveTool::Flatten, "Flatten", ToolCategory::Terrain, false),
    tool(
        ActiveTool::Floodfill,
        "Floodfill",
        ToolCategory::Terrain,
        false,
    ),
    tool(
        ActiveTool::FreehandDraw,
        "Freehand Draw",
        ToolCategory::Selection,
        false,
    ),
    tool(
        ActiveTool::FreehandSelect,
        "Freehand Select",
        ToolCategory::Selection,
        false,
    ),
    tool(
        ActiveTool::GradientPainter,
        "Gradient Painter",
        ToolCategory::Painting,
        false,
    ),
    tool(
        ActiveTool::LassoSelect,
        "Lasso Select",
        ToolCategory::Selection,
        false,
    ),
    tool(
        ActiveTool::MagicSelect,
        "Magic Select",
        ToolCategory::Selection,
        false,
    ),
    tool(ActiveTool::Melt, "Melt", ToolCategory::Terrain, false),
    tool(
        ActiveTool::NoisePainter,
        "Noise Painter",
        ToolCategory::Painting,
        false,
    ),
    tool(ActiveTool::Painter, "Painter", ToolCategory::Painting, true),
    tool(ActiveTool::Path, "Path", ToolCategory::Utility, false),
    tool(ActiveTool::Rock, "Rock", ToolCategory::Terrain, false),
    tool(ActiveTool::Roughen, "Roughen", ToolCategory::Terrain, false),
    tool(ActiveTool::Blend, "Blend", ToolCategory::Terrain, false),
    tool(ActiveTool::Ruler, "Ruler", ToolCategory::Utility, false),
    tool(
        ActiveTool::Annotation,
        "Annotation",
        ToolCategory::Utility,
        false,
    ),
    tool(
        ActiveTool::SculptDraw,
        "Sculpt Draw",
        ToolCategory::Terrain,
        false,
    ),
    tool(
        ActiveTool::Selection,
        "Selection",
        ToolCategory::Selection,
        true,
    ),
    tool(
        ActiveTool::Modelling,
        "Modelling",
        ToolCategory::Construction,
        false,
    ),
    tool(
        ActiveTool::Shape,
        "Shape",
        ToolCategory::Construction,
        false,
    ),
    tool(
        ActiveTool::Shatter,
        "Shatter",
        ToolCategory::Construction,
        false,
    ),
    tool(ActiveTool::Slope, "Slope", ToolCategory::Terrain, false),
    tool(ActiveTool::Smooth, "Smooth", ToolCategory::Terrain, false),
    tool(
        ActiveTool::Stamp,
        "Stamp",
        ToolCategory::Construction,
        false,
    ),
    tool(ActiveTool::Text, "Text", ToolCategory::Utility, false),
    tool(ActiveTool::Weld, "Weld", ToolCategory::Construction, false),
];

const fn tool(
    id: ActiveTool,
    name: &'static str,
    category: ToolCategory,
    implemented: bool,
) -> ToolDefinition {
    ToolDefinition {
        id,
        name,
        category,
        implemented,
    }
}

impl ActiveTool {
    pub fn definition(self) -> &'static ToolDefinition {
        TOOL_CATALOG
            .iter()
            .find(|definition| definition.id == self)
            .expect("every tool has a catalog entry")
    }
}

#[derive(Default)]
pub struct EditorState {
    pub active_tool: ActiveTool,
    first_corner: Option<BlockPos>,
    second_corner: Option<BlockPos>,
    selection_confirmed: bool,
}

impl EditorState {
    pub fn first_corner(&self) -> Option<BlockPos> {
        self.first_corner
    }

    pub fn set_first_corner(&mut self, pos: BlockPos) {
        self.first_corner = Some(pos);
        self.second_corner = None;
        self.selection_confirmed = false;
    }

    pub fn set_second_corner(&mut self, pos: BlockPos) {
        self.second_corner = Some(pos);
        self.selection_confirmed = false;
    }

    pub fn add_selection_click(&mut self, pos: BlockPos) {
        if self.first_corner.is_none() || self.second_corner.is_some() {
            self.first_corner = Some(pos);
            self.second_corner = None;
            self.selection_confirmed = false;
        } else {
            self.set_second_corner(pos);
        }
    }

    pub fn second_corner(&self) -> Option<BlockPos> {
        self.second_corner
    }

    pub fn confirm_selection(&mut self) -> bool {
        if self.first_corner.is_some() && self.second_corner.is_some() {
            if self.selection_confirmed {
                self.clear_selection();
            } else {
                self.selection_confirmed = true;
            }
            true
        } else {
            false
        }
    }

    pub fn clear_selection(&mut self) -> bool {
        let had_selection = self.first_corner.is_some() || self.second_corner.is_some();
        self.first_corner = None;
        self.second_corner = None;
        self.selection_confirmed = false;
        had_selection
    }

    pub fn selection(&self) -> Option<SelectionBounds> {
        if !self.selection_confirmed {
            return None;
        }
        Some(Selection::new(self.first_corner?, self.second_corner?).bounds())
    }
}
