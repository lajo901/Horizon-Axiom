mod brush;
mod brush_engine;
mod cursor_ray;
mod editor;
mod elevation;
mod history;
mod operation;
mod selection;
mod surface;

pub use brush::{BrushShape, Falloff};
pub use brush_engine::{
    BrushConfig, BrushError, BrushSample, BrushStroke, DEFAULT_MAX_BRUSH_SAMPLES, Dimensionality,
    Orientation,
};
pub use cursor_ray::{RayError, WorldRay, cursor_ray};
pub use editor::{ActiveTool, EditorState, TOOL_CATALOG, ToolCategory, ToolDefinition};
pub use elevation::{ElevationMode, apply_elevation};
pub use history::{EditHistory, HistoryDirection, HistoryError};
pub use operation::{
    BlockChange, BlockWrite, EditOperation, OperationBuildError, OperationExecutionError,
    OperationKind, OperationMetadata, OperationTransition, OperationWorld, PlannedBlockChange,
    PlannedOperation, WorldIdentity, execute_operation,
};
pub use selection::{
    BlockPos, ExplicitBlockSet, MAX_SELECTION_REGIONS, MAX_SELECTION_VOLUME, Selection,
    SelectionBounds, SelectionError, SelectionIter, SelectionOperation, SelectionSet,
};
pub use surface::surface_top_block_y;
