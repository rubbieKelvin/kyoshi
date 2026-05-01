use crate::transform::Transform2;

pub mod solver;

/// Dense runtime handle into [`Rig::nodes`] and parallel pose vectors.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeIndex(
    /// Zero-based index into [`Rig::nodes`] at the time this rig was built.
    pub u32,
);

impl NodeIndex {
    /// Array index for this node in rig pose vectors.
    pub fn index(self) -> usize {
        return self.0 as usize;
    }
}

/// Spring parameters for secondary motion on a node (`F = -k x - c v` on offsets).
#[derive(Clone, Debug, PartialEq)]
pub struct NodePhysicsParams {
    /// Spring constant `k` applied to offset translation and rotation.
    pub stiffness: f32,
    /// Damping coefficient `c` higher value dissipate motion faster.
    pub damping: f32,
}

/// One node in the hierarchy: optional parent, bind pose, and optional physics.
#[derive(Clone, Debug)]
pub struct Node {
    /// Debug / authoring name; lines up with `id` in `rig.json` when loaded from disk.
    pub name: String,
    /// Parent in the rig tree, or `None` for a root node.
    pub parent: Option<NodeIndex>,
    /// Default local transform when no animation override is present (the bind / rest pose).
    pub bind_rest: Transform2,
    /// When set, this node gets secondary spring motion on top of the animated pose.
    pub physics: Option<NodePhysicsParams>,
}

/// Validated hierarchy plus a cached parent-before-child visit order for solving.
#[derive(Clone, Debug)]
pub struct Rig {
    /// All nodes in builder order
    pub(crate) nodes: Vec<Node>,
    /// Visit sequence where each node appears after its parent (used by [`crate::rig::solver::solve_world_transforms`]).
    pub(crate) propagation_order: Vec<NodeIndex>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RigBuildError {
    InvalidParent {
        /// Node whose `parent` pointer failed validation.
        node: NodeIndex,
        /// The invalid parent reference stored on `node`.
        parent: NodeIndex,
    },
    /// Parent pointers are not all roots of disjoint trees covering every node (cycle or orphan).
    CycleOrUnreachableNodes,
}

impl Rig {
    /// Validates hierarchy and caches a parent-before-descendants visit order.
    pub fn try_new(nodes: Vec<Node>) -> Result<Self, RigBuildError> {
        let propagation_order = compute_propagation_order(&nodes)?;
        return Ok(Self {
            nodes,
            propagation_order,
        });
    }

    pub fn nodes(&self) -> &[Node] {
        return &self.nodes;
    }

    /// Mutable access to a single node for **non-topology** edits (`bind_rest`, `physics`, `name`).
    ///
    /// Callers must not mutate `parent`; the cached propagation order assumes the hierarchy
    /// stays the same as it was at [`Rig::try_new`] time. Topology changes require building
    /// a new [`Rig`] so the parent-before-child solve order remains valid.
    pub fn node_mut(&mut self, node: NodeIndex) -> Option<&mut Node> {
        return self.nodes.get_mut(node.index());
    }

    pub fn propagation_order(&self) -> &[NodeIndex] {
        return &self.propagation_order;
    }

    pub fn node_count(&self) -> usize {
        return self.nodes.len();
    }
}

/// Builds a preorder traversal list so each parent appears before its descendants.
fn compute_propagation_order(nodes: &[Node]) -> Result<Vec<NodeIndex>, RigBuildError> {
    let node_count = nodes.len();
    for (node_array_index, node) in nodes.iter().enumerate() {
        let node_handle = NodeIndex(node_array_index as u32);
        if let Some(parent_handle) = node.parent {
            if parent_handle.index() >= node_count {
                return Err(RigBuildError::InvalidParent {
                    node: node_handle,
                    parent: parent_handle,
                });
            }
            if parent_handle.index() == node_array_index {
                return Err(RigBuildError::InvalidParent {
                    node: node_handle,
                    parent: parent_handle,
                });
            }
        }
    }

    validate_parent_chains_terminate(nodes)?;

    let mut children_by_parent: Vec<Vec<usize>> = vec![Vec::new(); node_count];
    for (node_array_index, node) in nodes.iter().enumerate() {
        if let Some(parent_handle) = node.parent {
            children_by_parent[parent_handle.index()].push(node_array_index);
        }
    }

    let mut visited = vec![false; node_count];
    let mut preorder_indices = Vec::with_capacity(node_count);
    for node_array_index in 0..node_count {
        if nodes[node_array_index].parent.is_none() {
            dfs_preorder(
                node_array_index,
                &children_by_parent,
                &mut visited,
                &mut preorder_indices,
            )?;
        }
    }

    if preorder_indices.len() != node_count {
        return Err(RigBuildError::CycleOrUnreachableNodes);
    }

    return Ok(preorder_indices
        .into_iter()
        .map(|node_array_index| NodeIndex(node_array_index as u32))
        .collect());
}

/// Depth-first preorder from `current_node_array_index`, pushing each node once.
fn dfs_preorder(
    current_node_array_index: usize,
    children_by_parent: &[Vec<usize>],
    visited: &mut [bool],
    preorder_indices: &mut Vec<usize>,
) -> Result<(), RigBuildError> {
    if visited[current_node_array_index] {
        return Err(RigBuildError::CycleOrUnreachableNodes);
    }
    visited[current_node_array_index] = true;
    preorder_indices.push(current_node_array_index);
    for child_array_index in &children_by_parent[current_node_array_index] {
        dfs_preorder(
            *child_array_index,
            children_by_parent,
            visited,
            preorder_indices,
        )?;
    }
    return Ok(());
}

/// Walks parent pointers from every node; long chains imply a cycle.
fn validate_parent_chains_terminate(nodes: &[Node]) -> Result<(), RigBuildError> {
    let node_count = nodes.len();
    for start_node_index in 0..node_count {
        let mut hop_count = 0usize;
        let mut walk_cursor = Some(start_node_index);
        while let Some(current_node_index) = walk_cursor {
            if hop_count > node_count {
                return Err(RigBuildError::CycleOrUnreachableNodes);
            }
            walk_cursor = nodes[current_node_index]
                .parent
                .map(|parent_handle| parent_handle.index());
            hop_count += 1;
        }
    }
    return Ok(());
}
