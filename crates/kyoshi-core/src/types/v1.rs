//! Types mirroring `rig.json` V1 from SPEC.md for future `.rsav` loading.

use serde::{Deserialize, Serialize};

/// Top-level serialized rig; version selects which chunk readers run on load.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigDefinition {
    /// Schema / format tag from disk (e.g. `"1.0"`).
    pub version: String,
    /// Ordered node list; parents may reference ids defined earlier or by string lookup on load.
    pub nodes: Vec<NodeDefinition>,
}

/// One node as authored on disk (string ids and optional physics block).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeDefinition {
    /// Stable string id used for parenting and editor selection.
    pub id: String,
    /// Parent node's `id`, or `None` for roots.
    pub parent: Option<String>,
    /// PNG or asset file name under the `.rsav` `/assets` directory.
    pub asset: Option<String>,
    /// Local placement and uniform scale for this layer at bind time.
    pub transform: TransformDef,
    /// Optional spring settings; omitted when the layer is kinematic-only.
    pub physics: Option<PhysicsDef>,
}

/// Uniform scale plus translation used in early `rig.json` examples.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransformDef {
    /// Local X translation relative to the parent (same units as the rig).
    pub x: f32,
    /// Local Y translation relative to the parent.
    pub y: f32,
    /// Uniform scale factor applied to the sprite or mesh for this node.
    pub scale: f32,
}

/// Spring tuning when physics is enabled for a layer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PhysicsDef {
    /// When false, loaders may ignore the spring parameters for this node.
    pub enabled: bool,
    /// Serialized stiffness; maps into runtime [`crate::rig::NodePhysicsParams::stiffness`].
    pub stiffness: f32,
    /// Serialized damping; maps into runtime [`crate::rig::NodePhysicsParams::damping`].
    pub damping: f32,
}
