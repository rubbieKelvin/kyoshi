//! Declarative description of an avatar rig (serialized to JSON inside `.rsav`).

use serde::{Deserialize, Serialize};

/// Stable identifier for a layer in config and tooling.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RigLayerId(pub String);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigModel {
    /// Root layer id — typically the base body.
    pub root: RigLayerId,
    pub layers: Vec<RigLayerDesc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigLayerDesc {
    pub id: RigLayerId,
    /// Parent in the transform tree; `None` only for root.
    pub parent: Option<RigLayerId>,
    /// Path to texture inside the package, e.g. `textures/head.png`.
    pub texture: String,
    /// Local offset from parent origin in rig space (logical units, e.g. pixels at 1:1 import).
    pub translation: [f32; 2],
    /// Rotation in radians around `pivot`.
    pub rotation: f32,
    /// Scale relative to parent.
    pub scale: [f32; 2],
    /// Normalized pivot in sprite space (0–1), e.g. shoulder for an arm.
    pub pivot: [f32; 2],
    /// Optional spring on this layer (inheritance of motion is handled in the engine).
    pub spring: Option<SpringParams>,
    /// Layer responsibility flags for systems (mouth, eyes, …).
    pub role: LayerRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LayerRole {
    #[default]
    Generic,
    Base,
    Head,
    Eyes,
    Mouth,
    HairBack,
    HairFront,
    Accessory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpringParams {
    pub stiffness: f32,
    pub damping: f32,
}

/// Per-joint tuning for procedural animation (future: exposed in editor).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigJoint {
    pub layer: RigLayerId,
    pub breath_amplitude: Option<f32>,
    pub breath_frequency_hz: Option<f32>,
}
