use glam::Affine2;

use crate::rig::Rig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RigSolveError {
    LocalCountMismatch {
        /// Number of locals required ([`crate::rig::Rig::node_count`]).
        expected: usize,
        /// Number of locals passed into [`solve_world_transforms`].
        actual: usize,
    },
}

/// Computes world-space affines from display locals using cached propagation order.
///
/// For each node: `world = world_parent * local` (root uses identity as parent world).
pub fn solve_world_transforms(
    rig: &Rig,
    display_locals: &[Affine2],
) -> Result<Vec<Affine2>, RigSolveError> {
    let node_count = rig.node_count();
    if display_locals.len() != node_count {
        return Err(RigSolveError::LocalCountMismatch {
            expected: node_count,
            actual: display_locals.len(),
        });
    }

    let mut world_transforms = vec![Affine2::IDENTITY; node_count];
    for &node_handle in rig.propagation_order() {
        let node_array_index = node_handle.index();
        let parent_world_affine = match rig.nodes()[node_array_index].parent {
            Some(parent_handle) => world_transforms[parent_handle.index()],
            None => Affine2::IDENTITY,
        };
        world_transforms[node_array_index] =
            parent_world_affine * display_locals[node_array_index];
    }
    return Ok(world_transforms);
}

/// Convenience: one identity local transform per node (useful for debug harnesses).
pub fn identity_locals(node_count: usize) -> Vec<Affine2> {
    return vec![Affine2::IDENTITY; node_count];
}
