//! Authoritative rig data for the current session (`RigModel`) and spawned entity lookup.

use std::collections::HashMap;

use avatar_core::rig::RigModel;
use bevy::prelude::*;

#[derive(Resource, Clone)]
pub struct RigDocument {
    pub model: RigModel,
}

impl RigDocument {
    /// Loads the embedded demo rig (same source as [`crate::plugins::rig_scene`] previously used).
    pub fn demo() -> Self {
        const DEMO_JSON: &str = include_str!("../../assets/rig/demo.json");
        return Self {
            model: serde_json::from_str(DEMO_JSON).expect("parse embedded demo rig JSON"),
        };
    }
}

/// Spawn-time map from layer id string to ECS entity; filled when the rig finishes spawning.
#[derive(Resource, Default)]
pub struct RigEntityIndex(pub HashMap<String, Entity>);
