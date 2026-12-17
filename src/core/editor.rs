#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActiveTool {
    #[default]
    Elevation,
    Selection,
    Fill,
    Painter,
}

#[derive(Default)]
pub struct EditorState {
    pub active_tool: ActiveTool,
    first_corner: Option<BlockPos>,
    second_corner: Option<BlockPos>,
}

impl EditorState {
    pub fn set_first_corner(&mut self, pos: BlockPos) {
        self.first_corner = Some(pos);
        self.second_corner = None;
    }

    pub fn set_second_corner(&mut self, pos: BlockPos) {
        self.second_corner = Some(pos);
    }

    pub fn selection(&self) -> Option<SelectionBounds> {
        Some(Selection::new(self.first_corner?, self.second_corner?).bounds())
    }
}
use super::{BlockPos, Selection, SelectionBounds};
