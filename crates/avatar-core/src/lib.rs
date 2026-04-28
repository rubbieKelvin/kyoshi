//! Core domain types shared by the runner, editor tooling, and future `.rsav` packaging.
//! Let's Keep this crate **engine-agnostic** (no Bevy types) so it stays easy to test and reuse.

#![forbid(unsafe_code)]

pub mod package;
pub mod rig;

pub use rig::{RigJoint, RigLayerDesc, RigModel};
