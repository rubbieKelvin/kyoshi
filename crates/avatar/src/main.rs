//! Stream Avatar — interactive layered 2D rig runtime.
//!
//! Assets load from `./assets/` under this crate (`crates/avatar/assets`) via Bevy’s default
//! `FileAssetReader` base path (`CARGO_MANIFEST_DIR` when running under `cargo`).

mod plugins;

use bevy::prelude::*;
use plugins::AvatarPlugins;

fn main() -> AppExit {
    return App::new()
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
