pub mod avatar_document;
mod bottom_panel;
mod canvas;
mod left_sidebar;
mod right_inspector;
mod toolbar;

use std::sync::Arc;

use gpui::RenderImage;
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

/// Pre-read data for one node sprite in the viewport.
#[derive(Clone)]
pub struct ViewportNodeData {
    pub name: String,
    /// World-space x position in rig units (derived from world affine translation).
    pub world_x: f32,
    /// World-space y position in rig units.
    pub world_y: f32,
    /// World-space rotation in radians (derived from world affine).
    pub world_rotation: f32,
    /// World-space scale (derived from world affine).
    pub world_scale: (f32, f32),
    /// Whether this node is the current selection.
    pub is_selected: bool,
    /// Pre-uploaded GPU sprite texture (procedural placeholder or loaded PNG).
    pub sprite: Option<Arc<RenderImage>>,
}
