//! Top-level plugin groups. Add new modules as `pub mod foo;` and chain `.add_plugins(...)`.

mod camera;
mod dev;

use bevy::prelude::*;

pub struct AvatarPlugins;

impl Plugin for AvatarPlugins {
    fn build(&self, app: &mut App) {
        app.add_plugins(camera::Camera2dPlugin)
            .add_plugins(dev::DevGridPlugin);
    }
}
