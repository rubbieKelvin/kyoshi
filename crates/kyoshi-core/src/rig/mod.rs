use crate::transform::Transform2;
pub mod solver;

/// Dense runtime handle into [`Rig::nodes`](crate::rig::Rig).
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeIndex(pub u32);

impl NodeIndex {
    pub fn index(self) -> usize {
        return self.0 as usize;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NodePhysicsParams {
    pub stiffness: f32,
    pub damping: f32,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub parent: Option<NodeIndex>,
    pub bind_rest: Transform2,
    pub physics: Option<NodePhysicsParams>,
}

#[derive(Clone, Debug)]
pub struct Rig {
    pub(crate) nodes: Vec<Node>,
    pub(crate) propagation_order: Vec<NodeIndex>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RigBuildError {
    InvalidParent { node: NodeIndex, parent: NodeIndex },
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

    pub fn propagation_order(&self) -> &[NodeIndex] {
        return &self.propagation_order;
    }

    pub fn node_count(&self) -> usize {
        return self.nodes.len();
    }
}

fn compute_propagation_order(nodes: &[Node]) -> Result<Vec<NodeIndex>, RigBuildError> {
    let n = nodes.len();
    for (i, node) in nodes.iter().enumerate() {
        let idx = NodeIndex(i as u32);
        if let Some(p) = node.parent {
            if p.index() >= n {
                return Err(RigBuildError::InvalidParent {
                    node: idx,
                    parent: p,
                });
            }
            if p.index() == i {
                return Err(RigBuildError::InvalidParent {
                    node: idx,
                    parent: p,
                });
            }
        }
    }

    validate_parent_walks_bound(nodes)?;

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, node) in nodes.iter().enumerate() {
        if let Some(p) = node.parent {
            children[p.index()].push(i);
        }
    }

    let mut visited = vec![false; n];
    let mut order = Vec::with_capacity(n);
    for i in 0..n {
        if nodes[i].parent.is_none() {
            dfs_preorder(i, &children, &mut visited, &mut order)?;
        }
    }

    if order.len() != n {
        return Err(RigBuildError::CycleOrUnreachableNodes);
    }

    return Ok(order.into_iter().map(|i| NodeIndex(i as u32)).collect());
}

fn dfs_preorder(
    idx: usize,
    children: &[Vec<usize>],
    visited: &mut [bool],
    order: &mut Vec<usize>,
) -> Result<(), RigBuildError> {
    if visited[idx] {
        return Err(RigBuildError::CycleOrUnreachableNodes);
    }
    visited[idx] = true;
    order.push(idx);
    for &child in &children[idx] {
        dfs_preorder(child, children, visited, order)?;
    }
    return Ok(());
}

fn validate_parent_walks_bound(nodes: &[Node]) -> Result<(), RigBuildError> {
    let n = nodes.len();
    for start in 0..n {
        let mut steps = 0usize;
        let mut cur = Some(start);
        while let Some(ci) = cur {
            if steps > n {
                return Err(RigBuildError::CycleOrUnreachableNodes);
            }
            cur = nodes[ci].parent.map(|p| p.index());
            steps += 1;
        }
    }
    return Ok(());
}
