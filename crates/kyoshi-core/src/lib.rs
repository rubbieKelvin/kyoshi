//! kyoshi-core: rendering, rig, animation, and physics engine (no UI).
//!
//! ## Pose model
//!
//! - Each [`crate::rig::Node`] carries a bind/rest [`crate::transform::Transform2`] used as the
//!   authoring default (also useful when a sparse pose format arrives later).
//! - Animation [`crate::animation::AnimationStateMachine`] stores **absolute local** transforms per
//!   logical state, dense and aligned by [`crate::rig::NodeIndex`].
//!
//! ## Deterministic update order
//!
//! 1. Advance [`crate::animation::AnimationStateMachine::step`] and sample locals via
//!    [`crate::animation::AnimationStateMachine::sample_locals`] → animated locals (`Transform2`).
//! 2. Step [`crate::physics::PhysicsSim::step_fixed`] so offsets decay toward the animated pose as
//!    equilibrium (`F = -k x - c v` on translation/rotation offsets).
//! 3. Apply offsets via [`crate::physics::PhysicsSim::apply_offsets`] → display locals (`Affine2`).
//! 4. Solve hierarchy using [`crate::rig::solver::solve_world_transforms`] → world `Affine2` chain.

pub mod animation;
pub mod easing;
pub mod physics;
pub mod prelude;
pub mod render;
pub mod rig;
pub mod transform;
pub mod types;
