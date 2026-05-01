use glam::Affine2;

use crate::rig::Rig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RigSolveError {
    LocalCountMismatch { expected: usize, actual: usize },
}

/// Computes world-space affines from display locals using cached propagation order.
///
/// For each node `i`: `world[i] = world[parent(i)] * locals[i]` (root uses identity parent).
pub fn solve_world_transforms(rig: &Rig, locals: &[Affine2]) -> Result<Vec<Affine2>, RigSolveError> {
    let n = rig.node_count();
    if locals.len() != n {
        return Err(RigSolveError::LocalCountMismatch {
            expected: n,
            actual: locals.len(),
        });
    }

    let mut worlds = vec![Affine2::IDENTITY; n];
    for &idx in rig.propagation_order() {
        let i = idx.index();
        let parent_world = match rig.nodes()[i].parent {
            Some(p) => worlds[p.index()],
            None => Affine2::IDENTITY,
        };
        worlds[i] = parent_world * locals[i];
    }
    return Ok(worlds);
}

pub fn identity_locals(node_count: usize) -> Vec<Affine2> {
    return vec![Affine2::IDENTITY; node_count];
}
