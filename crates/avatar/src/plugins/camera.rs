//! orthographic 2D camera for avatar composition

use bevy::prelude::*;
use bevy_egui::EguiStartupSet;

pub struct Camera2dPlugin;

impl Plugin for Camera2dPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PreStartup,
            spawn_camera.before(EguiStartupSet::InitContexts),
        );
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((Camera2d, Transform::from_xyz(0.0, 0.0, 1000.0)));
}
