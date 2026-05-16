pub mod avatar_document;
mod bottom_panel;
mod canvas;
mod left_sidebar;
mod right_inspector;
mod toolbar;

use kyoshi_core::prelude::{NodeIndex, NodePhysicsParams, Transform2};

pub use avatar_document::AvatarDocument;
pub use bottom_panel::*;
pub use canvas::*;
pub use left_sidebar::*;
pub use right_inspector::*;
pub use toolbar::*;

/// Pre-read data for one row in the layer list (left sidebar).
#[derive(Clone, Debug)]
pub struct LayerRowData {
    pub node_index: NodeIndex,
    pub name: String,
    pub indent_depth: usize,
    pub is_selected: bool,
}

/// Pre-read data for the right inspector panel.
#[derive(Clone, Debug)]
pub struct InspectorData {
    pub node_index: NodeIndex,
    pub name: String,
    pub transform: Transform2,
    pub physics: Option<NodePhysicsParams>,
    pub visible: bool,
}

/// Pre-read data for one node marker in the viewport.
#[derive(Clone, Debug)]
pub struct ViewportNodeData {
    pub name: String,
    pub world_x: f32,
    pub world_y: f32,
    pub is_selected: bool,
}
