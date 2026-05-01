use glam::{Affine2, Vec2};

use crate::rig::{NodeIndex, Rig};
use crate::transform::Transform2;

/// Per-node spring offsets applied after animated locals (`animated_affine * offset_affine`).
#[derive(Clone, Copy, Debug)]
pub struct PhysicsState {
    /// Extra translation layered after the animated pose, pulled toward zero by the spring.
    pub offset_translation: Vec2,
    /// Linear velocity of [`Self::offset_translation`] used by semi-implicit Euler integration.
    pub velocity: Vec2,
    /// Extra rotation (radians) layered after the animated pose, also pulled toward zero.
    pub offset_rotation: f32,
    /// Angular velocity of [`Self::offset_rotation`] used during integration.
    pub angular_velocity: f32,
}

impl Default for PhysicsState {
    fn default() -> Self {
        return Self {
            offset_translation: Vec2::ZERO,
            velocity: Vec2::ZERO,
            offset_rotation: 0.0,
            angular_velocity: 0.0,
        };
    }
}

/// Optional per-node physics slots aligned with [`Rig::nodes`].
pub struct PhysicsSim {
    /// Parallel to [`Rig::nodes`]: `Some` only where that node has [`crate::rig::NodePhysicsParams`].
    node_states: Vec<Option<PhysicsState>>,
}

impl PhysicsSim {
    /// Allocates spring state only where the rig node defines [`crate::rig::NodePhysicsParams`].
    pub fn new_for_rig(rig: &Rig) -> Self {
        let node_states = rig
            .nodes()
            .iter()
            .map(|node| {
                if node.physics.is_some() {
                    Some(PhysicsState::default())
                } else {
                    None
                }
            })
            .collect();
        return Self { node_states };
    }

    /// Semi-implicit Euler on offsets pulled toward identity (`F = -k x - c v`).
    ///
    /// Uses a fixed `dt`; callers accumulate remainder externally if needed.
    pub fn step_fixed(&mut self, rig: &Rig, dt_secs: f32) {
        if dt_secs <= 0.0 {
            return;
        }

        for node_array_index in 0..rig.nodes().len() {
            let Some(physics_params) = rig.nodes()[node_array_index].physics.as_ref() else {
                continue;
            };
            let Some(physics_state) = self.node_states[node_array_index].as_mut() else {
                continue;
            };

            let stiffness = physics_params.stiffness;
            let damping = physics_params.damping;

            let translation_acceleration =
                -stiffness * physics_state.offset_translation - damping * physics_state.velocity;
            physics_state.velocity += translation_acceleration * dt_secs;
            physics_state.offset_translation += physics_state.velocity * dt_secs;

            let rotation_acceleration = -stiffness * physics_state.offset_rotation
                - damping * physics_state.angular_velocity;
            physics_state.angular_velocity += rotation_acceleration * dt_secs;
            physics_state.offset_rotation += physics_state.angular_velocity * dt_secs;
        }
    }

    /// Converts animated TRS locals into display affines by right-multiplying physics offsets.
    pub fn apply_offsets(&self, animated_locals: &[Transform2]) -> Vec<Affine2> {
        debug_assert_eq!(animated_locals.len(), self.node_states.len());

        let mut display_locals = Vec::with_capacity(animated_locals.len());
        for node_array_index in 0..animated_locals.len() {
            let display_affine = match &self.node_states[node_array_index] {
                Some(physics_state) => {
                    let offset_affine = Affine2::from_scale_angle_translation(
                        Vec2::ONE,
                        physics_state.offset_rotation,
                        physics_state.offset_translation,
                    );
                    animated_locals[node_array_index].to_affine() * offset_affine
                }
                None => animated_locals[node_array_index].to_affine(),
            };
            display_locals.push(display_affine);
        }
        return display_locals;
    }

    pub fn impulse_translation(&mut self, node: NodeIndex, impulse_velocity_delta: Vec2) {
        let Some(slot) = self.node_states.get_mut(node.index()) else {
            return;
        };
        let Some(physics_state) = slot.as_mut() else {
            return;
        };
        physics_state.velocity += impulse_velocity_delta;
    }

    pub fn impulse_rotation(&mut self, node: NodeIndex, impulse_angular_velocity_delta: f32) {
        let Some(slot) = self.node_states.get_mut(node.index()) else {
            return;
        };
        let Some(physics_state) = slot.as_mut() else {
            return;
        };
        physics_state.angular_velocity += impulse_angular_velocity_delta;
    }
}
