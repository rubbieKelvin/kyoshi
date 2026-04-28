//! Stream Avatar — interactive layered 2D rig runtime.

mod plugins;

use bevy::prelude::*;
use plugins::AvatarPlugins;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Stream Avatar".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(AvatarPlugins)
        .run();
}
