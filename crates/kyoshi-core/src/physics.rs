use glam::{Affine2, Vec2};

use crate::rig::{NodeIndex, Rig};
use crate::transform::Transform2;

/// Per-node spring state layered after animated locals (`animated * delta_affine`).
#[derive(Clone, Copy, Debug)]
pub struct PhysicsState {
    pub offset_translation: Vec2,
    pub velocity: Vec2,
    pub offset_rotation: f32,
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

pub struct PhysicsSim {
    entries: Vec<Option<PhysicsState>>,
}

impl PhysicsSim {
    pub fn new_for_rig(rig: &Rig) -> Self {
        let entries = rig
            .nodes()
            .iter()
            .map(|n| {
                if n.physics.is_some() {
                    Some(PhysicsState::default())
                } else {
                    None
                }
            })
            .collect();
        return Self { entries };
    }

    /// Semi-implicit Euler on offsets pulled toward identity (`F = -k x - c v`).
    ///
    /// Uses a fixed `dt`; callers accumulate remainder externally if needed.
    pub fn step_fixed(&mut self, rig: &Rig, dt: f32) {
        if dt <= 0.0 {
            return;
        }

        for i in 0..rig.nodes().len() {
            let Some(params) = rig.nodes()[i].physics.as_ref() else {
                continue;
            };
            let Some(ps) = self.entries[i].as_mut() else {
                continue;
            };

            let k = params.stiffness;
            let c = params.damping;

            let accel_trans = -k * ps.offset_translation - c * ps.velocity;
            ps.velocity += accel_trans * dt;
            ps.offset_translation += ps.velocity * dt;

            let accel_rot = -k * ps.offset_rotation - c * ps.angular_velocity;
            ps.angular_velocity += accel_rot * dt;
            ps.offset_rotation += ps.angular_velocity * dt;
        }
    }

    pub fn apply_offsets(&self, animated_locals: &[Transform2]) -> Vec<Affine2> {
        debug_assert_eq!(animated_locals.len(), self.entries.len());
        let mut out = Vec::with_capacity(animated_locals.len());
        for i in 0..animated_locals.len() {
            let affine = match &self.entries[i] {
                Some(ps) => {
                    let delta =
                        Affine2::from_scale_angle_translation(Vec2::ONE, ps.offset_rotation, ps.offset_translation);
                    animated_locals[i].to_affine() * delta
                }
                None => animated_locals[i].to_affine(),
            };
            out.push(affine);
        }
        return out;
    }

    pub fn impulse_translation(&mut self, node: NodeIndex, impulse: Vec2) {
        let Some(slot) = self.entries.get_mut(node.index()) else {
            return;
        };
        let Some(ps) = slot.as_mut() else {
            return;
        };
        ps.velocity += impulse;
    }

    pub fn impulse_rotation(&mut self, node: NodeIndex, impulse: f32) {
        let Some(slot) = self.entries.get_mut(node.index()) else {
            return;
        };
        let Some(ps) = slot.as_mut() else {
            return;
        };
        ps.angular_velocity += impulse;
    }
}
