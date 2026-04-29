//! Top-level plugin groups. Add new modules as `pub mod foo;` and chain `.add_plugins(...)`.

mod camera;
mod dev;
mod editor;
mod idle;
mod rig_components;
mod rig_document;
mod rig_scene;
mod rig_sync;

use bevy::prelude::*;
use bevy_egui::EguiPlugin;

pub struct AvatarPlugins;

impl Plugin for AvatarPlugins {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin::default())
            .add_plugins(camera::Camera2dPlugin)
            .add_plugins(dev::DevGridPlugin)
            .add_plugins(rig_scene::RigScenePlugin)
            .add_plugins(idle::IdleAnimationPlugin)
            .add_plugins(editor::EditorPlugin);
    }
}
