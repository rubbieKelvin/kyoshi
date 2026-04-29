//! Procedural idle motion: breathing (base) and randomized eye blinks.

use std::f32::consts::TAU;

use avatar_core::rig::LayerRole;
use bevy::prelude::*;

use super::rig_components::{EyeBlink, RigLayerRole, RigRestTransform};

/// Vertical scale swing on base body: `scale_y *= 1 + A*sin(2π f t)`.
const BREATH_AMPLITUDE: f32 = 0.02;
const BREATH_FREQ_HZ: f32 = 0.3;

/// Full blink duration (close then open).
const BLINK_TOTAL_SECS: f32 = 0.15;

pub struct IdleAnimationPlugin;

impl Plugin for IdleAnimationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (apply_breathing, apply_eye_blink));
    }
}

pub(crate) fn apply_breathing(
    time: Res<Time>,
    mut q: Query<(&RigLayerRole, &RigRestTransform, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    let breath = 1.0 + BREATH_AMPLITUDE * (TAU * BREATH_FREQ_HZ * t).sin();

    for (role, rest, mut tr) in &mut q {
        if role.0 != LayerRole::Base {
            continue;
        }

        let r = rest.0;
        tr.translation = r.translation;
        tr.rotation = r.rotation;
        tr.scale = Vec3::new(r.scale.x, r.scale.y * breath, r.scale.z);
    }
}

fn blink_scale_factor(elapsed: f32) -> f32 {
    let half = BLINK_TOTAL_SECS * 0.5;
    if elapsed < half {
        1.0 - elapsed / half
    } else {
        (elapsed - half) / half
    }
}

pub(crate) fn apply_eye_blink(
    time: Res<Time>,
    mut q: Query<(&RigRestTransform, &mut Transform, &mut EyeBlink)>,
) {
    let dt = time.delta_secs();

    for (rest, mut tr, mut blink) in &mut q {
        let r = rest.0;

        match blink.active_elapsed {
            None => {
                blink.until_next_secs -= dt;
                if blink.until_next_secs <= 0.0 {
                    blink.active_elapsed = Some(0.0);
                }
                tr.translation = r.translation;
                tr.rotation = r.rotation;
                tr.scale = r.scale;
            }
            Some(mut elapsed) => {
                elapsed += dt;
                blink.active_elapsed = Some(elapsed);

                let factor = blink_scale_factor(elapsed);
                tr.translation = r.translation;
                tr.rotation = r.rotation;
                tr.scale = Vec3::new(r.scale.x, r.scale.y * factor, r.scale.z);

                if elapsed >= BLINK_TOTAL_SECS {
                    blink.active_elapsed = None;
                    blink.until_next_secs = blink.next_idle_delay();
                }
            }
        }
    }
}
