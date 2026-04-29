//! dev helpers (grid, gizmos)
//! TODO: flagg this behind a gate/feature

use bevy::prelude::*;

pub struct DevGridPlugin;

impl Plugin for DevGridPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, draw_origin_marker);
    }
}

fn draw_origin_marker(mut gizmos: Gizmos) {
    gizmos.circle_2d(Vec2::ZERO, 8.0, Color::srgb(0.3, 0.9, 0.4));
}
