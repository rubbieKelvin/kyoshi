//! Top-level plugin groups. Add new modules as `pub mod foo;` and chain `.add_plugins(...)`.

mod camera;
mod dev;
mod idle;
mod rig_components;
mod rig_scene;

use bevy::prelude::*;

pub struct AvatarPlugins;

impl Plugin for AvatarPlugins {
    fn build(&self, app: &mut App) {
        app.add_plugins(camera::Camera2dPlugin)
            .add_plugins(dev::DevGridPlugin)
            .add_plugins(rig_scene::RigScenePlugin)
            .add_plugins(idle::IdleAnimationPlugin);
    }
}
