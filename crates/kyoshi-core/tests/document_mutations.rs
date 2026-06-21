use glam::Vec2;
use kyoshi_core::prelude::*;

#[test]
fn add_node_increases_node_count() {
    // Simulate the topology rebuild pattern that AvatarDocument uses internally.
    let nodes = vec![Node {
        name: "body".into(),
        parent: None,
        bind_rest: Transform2::IDENTITY,
        physics: None,
    }];
    let rig = Rig::try_new(nodes).expect("valid rig");
    assert_eq!(rig.node_count(), 1);

    // Simulate adding a node: append and rebuild.
    let mut new_nodes = rig.nodes().to_vec();
    new_nodes.push(Node {
        name: "Layer 2".into(),
        parent: None,
        bind_rest: Transform2::IDENTITY,
        physics: None,
    });
    let new_rig = Rig::try_new(new_nodes).expect("valid rig after add");
    assert_eq!(new_rig.node_count(), 2);
    assert_eq!(new_rig.nodes()[1].name, "Layer 2");
}

#[test]
fn remove_node_decreases_count() {
    let nodes = vec![
        Node {
            name: "body".into(),
            parent: None,
            bind_rest: Transform2::IDENTITY,
            physics: None,
        },
        Node {
            name: "child".into(),
            parent: Some(NodeIndex(0)),
            bind_rest: Transform2::IDENTITY,
            physics: None,
        },
    ];
    let rig = Rig::try_new(nodes).expect("valid rig");
    assert_eq!(rig.node_count(), 2);

    // Remove child (index 1).
    let new_nodes: Vec<Node> = rig
        .nodes()
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 1)
        .map(|(_, n)| n.clone())
        .collect();
    let new_rig = Rig::try_new(new_nodes).expect("valid rig after remove");
    assert_eq!(new_rig.node_count(), 1);
    assert_eq!(new_rig.nodes()[0].name, "body");
}

#[test]
fn update_transform_changes_bind_rest() {
    let nodes = vec![Node {
        name: "body".into(),
        parent: None,
        bind_rest: Transform2::IDENTITY,
        physics: None,
    }];
    let mut rig = Rig::try_new(nodes).expect("valid rig");
    assert_eq!(rig.nodes()[0].bind_rest.translation.x, 0.0);

    // Simulate update_node_transform.
    let new_transform = Transform2::new(Vec2::new(100.0, -50.0), 0.5, Vec2::new(2.0, 2.0));
    if let Some(node) = rig.node_mut(NodeIndex(0)) {
        node.bind_rest = new_transform;
    }
    assert_eq!(rig.nodes()[0].bind_rest.translation.x, 100.0);
    assert_eq!(rig.nodes()[0].bind_rest.translation.y, -50.0);
    assert_eq!(rig.nodes()[0].bind_rest.rotation, 0.5);
    assert_eq!(rig.nodes()[0].bind_rest.scale.x, 2.0);
}

#[test]
fn rebuild_after_topology_change_preserves_rig_validity() {
    // Simulate a more complex add+remove sequence ensuring rig stays valid.
    let nodes = vec![
        Node {
            name: "root".into(),
            parent: None,
            bind_rest: Transform2::IDENTITY,
            physics: None,
        },
        Node {
            name: "leaf".into(),
            parent: Some(NodeIndex(0)),
            bind_rest: Transform2::new(Vec2::new(10.0, 20.0), 0.0, Vec2::ONE),
            physics: Some(NodePhysicsParams {
                stiffness: 0.5,
                damping: 0.9,
            }),
        },
    ];
    let rig = Rig::try_new(nodes).expect("valid rig");
    assert_eq!(rig.node_count(), 2);

    // Remove leaf, add new child — ensure propagation order is correct.
    let mut new_nodes: Vec<Node> = rig
        .nodes()
        .iter()
        .enumerate()
        .filter(|(i, _)| *i == 0)
        .map(|(_, n)| n.clone())
        .collect();
    new_nodes.push(Node {
        name: "new_child".into(),
        parent: Some(NodeIndex(0)),
        bind_rest: Transform2::IDENTITY,
        physics: None,
    });
    let new_rig = Rig::try_new(new_nodes).expect("valid after rebuild");
    assert_eq!(new_rig.node_count(), 2);
    // Propagation order: root then child.
    assert_eq!(new_rig.propagation_order().len(), 2);
    assert_eq!(new_rig.propagation_order()[0], NodeIndex(0)); // root first
    assert_eq!(new_rig.propagation_order()[1], NodeIndex(1)); // child after
}
