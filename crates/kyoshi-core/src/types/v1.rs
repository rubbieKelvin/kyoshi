//! Types mirroring `rig.json` V1 from SPEC.md for future `.rsav` loading.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigDefinition {
    pub version: String,
    pub nodes: Vec<NodeDefinition>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeDefinition {
    pub id: String,
    pub parent: Option<String>,
    pub asset: Option<String>,
    pub transform: TransformDef,
    pub physics: Option<PhysicsDef>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransformDef {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PhysicsDef {
    pub enabled: bool,
    pub stiffness: f32,
    pub damping: f32,
}
