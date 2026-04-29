//! Components shared by rig spawn and animation systems.

use avatar_core::rig::{LayerRole, RigLayerId};
use bevy::prelude::*;

#[derive(Component, Clone, Debug)]
pub struct RigLayer(#[allow(dead_code)] pub RigLayerId);

#[derive(Component, Debug)]
pub struct RigRoot;

#[derive(Component, Clone, Copy, Debug)]
pub struct RigLayerRole(pub LayerRole);

/// Authoritative rest pose from the rig file (translation / rotation / scale before procedural layers).
#[derive(Component, Clone, Copy, Debug)]
pub struct RigRestTransform(pub Transform);

#[derive(Component, Debug)]
pub struct EyeBlink {
    pub until_next_secs: f32,
    pub active_elapsed: Option<f32>,
    rng_state: u32,
}

impl EyeBlink {
    pub fn new_seeded(rng_state: u32) -> Self {
        let mut b = Self {
            until_next_secs: 0.0,
            active_elapsed: None,
            rng_state,
        };
        b.until_next_secs = b.next_idle_delay();
        return b;
    }

    /// Next random delay in `[3, 6)` seconds (deterministic LCG, no extra crate).
    pub fn next_idle_delay(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        let u = (self.rng_state >> 8) as f32 / (1u32 << 24) as f32;
        return u * 3.0 + 3.0;
    }
}
