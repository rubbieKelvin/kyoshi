//! Core domain types shared by the runner, editor tooling, and future `.rsav` packaging.
//!
//! Keep this crate **engine-agnostic** (no Bevy types) so it stays easy to test and reuse.

#![forbid(unsafe_code)]

pub mod rig;
pub mod package;

pub use rig::{RigJoint, RigLayerDesc, RigModel};
