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
}
