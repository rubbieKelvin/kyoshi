use glam::{Affine2, Vec2};
use kyoshi_core::prelude::*;
use kyoshi_core::types;
use std::collections::HashMap;

/// Returns true when two vectors are within `epsilon` in Euclidean distance.
fn vec2_approx_equal(first: Vec2, second: Vec2, epsilon: f32) -> bool {
    return (first - second).length() < epsilon;
}

#[test]
fn hierarchy_world_transforms_accumulate_parents() {
    let nodes = vec![
        Node {
            name: "body".into(),
            parent: None,
            bind_rest: Transform2::IDENTITY,
            physics: None,
        },
        Node {
            name: "head".into(),
            parent: Some(NodeIndex(0)),
            bind_rest: Transform2::IDENTITY,
            physics: None,
        },
    ];

    let rig = Rig::try_new(nodes).expect("valid tree");
    let display_locals = vec![
        Transform2::IDENTITY.to_affine(),
        Transform2::new(Vec2::new(10.0, 20.0), 0.0, Vec2::ONE).to_affine(),
    ];

    let world_transforms = solve_world_transforms(&rig, &display_locals).expect("solve");

    assert_eq!(world_transforms.len(), 2);
    assert_eq!(world_transforms[0], Affine2::IDENTITY);
    assert!(vec2_approx_equal(
        world_transforms[1].translation,
        Vec2::new(10.0, 20.0),
        1e-5
    ));
}

#[test]
fn animation_blends_halfway_linear() {
    let nodes = vec![
        Node {
            name: "a".into(),
            parent: None,
            bind_rest: Transform2::IDENTITY,
            physics: None,
        },
        Node {
            name: "b".into(),
            parent: Some(NodeIndex(0)),
            bind_rest: Transform2::IDENTITY,
            physics: None,
        },
    ];
    let rig = Rig::try_new(nodes).expect("rig");
    let node_count = rig.node_count();

    let idle_pose = vec![Transform2::IDENTITY; node_count];
    let speaking_pose = vec![
        Transform2::IDENTITY,
        Transform2::new(Vec2::new(100.0, 0.0), 0.0, Vec2::ONE),
    ];

    let mut poses_by_state = HashMap::new();
    poses_by_state.insert("idle".into(), idle_pose);
    poses_by_state.insert("speaking".into(), speaking_pose);

    let mut machine =
        AnimationStateMachine::try_new(node_count, "idle".into(), poses_by_state).expect("machine");
    machine
        .begin_transition("speaking".into(), 2.0, Easing::Linear)
        .expect("transition");
    machine.step(1.0);

    let blended_locals = machine.sample_locals().expect("sample");
    assert_eq!(blended_locals.len(), node_count);
    assert!(vec2_approx_equal(
        blended_locals[0].translation,
        Vec2::ZERO,
        1e-5
    ));
    assert!(vec2_approx_equal(
        blended_locals[1].translation,
        Vec2::new(50.0, 0.0),
        1e-4
    ));
}

#[test]
fn spring_offset_decays_after_impulse() {
    let nodes = vec![
        Node {
            name: "root".into(),
            parent: None,
            bind_rest: Transform2::IDENTITY,
            physics: None,
        },
        Node {
            name: "hair".into(),
            parent: Some(NodeIndex(0)),
            bind_rest: Transform2::IDENTITY,
            physics: Some(NodePhysicsParams {
                stiffness: 40.0,
                damping: 10.0,
            }),
        },
    ];
    let rig = Rig::try_new(nodes).expect("rig");
    let mut physics_sim = PhysicsSim::new_for_rig(&rig);

    physics_sim.impulse_translation(NodeIndex(1), Vec2::new(6.0, 0.0));

    let fixed_dt_secs = 1.0 / 60.0;
    let animated_rest_pose = vec![Transform2::IDENTITY; rig.node_count()];
    let mut last_offset_length = 0.0f32;
    for _step_index in 0..360 {
        physics_sim.step_fixed(&rig, fixed_dt_secs);
        let display_locals = physics_sim.apply_offsets(&animated_rest_pose);
        last_offset_length = display_locals[1].translation.length();
        assert!(last_offset_length.is_finite());
    }

    assert!(last_offset_length < 0.08);
}

#[test]
fn rig_definition_v1_roundtrips_json() {
    let definition = types::v1::RigDefinition {
        version: "1.0".into(),
        nodes: vec![types::v1::NodeDefinition {
            id: "head".into(),
            parent: Some("body".into()),
            asset: Some("head.png".into()),
            transform: types::v1::TransformDef {
                x: 0.0,
                y: -120.0,
                scale: 1.0,
            },
            physics: Some(types::v1::PhysicsDef {
                enabled: true,
                stiffness: 0.15,
                damping: 0.8,
            }),
        }],
    };

    let json = serde_json::to_string(&definition).expect("serialize");
    let parsed: types::v1::RigDefinition = serde_json::from_str(&json).expect("deserialize");

    assert_eq!(parsed.version, definition.version);
    assert_eq!(parsed.nodes.len(), 1);
    assert_eq!(parsed.nodes[0].id, "head");
}

#[test]
fn set_state_changes_current_and_clears_transition() {
    let node_count = 2;
    let idle = vec![Transform2::IDENTITY; node_count];
    let speaking = vec![
        Transform2::IDENTITY,
        Transform2::new(Vec2::new(100.0, 0.0), 0.0, Vec2::ONE),
    ];
    let mut poses = HashMap::new();
    poses.insert("idle".into(), idle);
    poses.insert("speaking".into(), speaking);

    let mut machine =
        AnimationStateMachine::try_new(node_count, "idle".into(), poses).expect("machine");
    assert_eq!(machine.current_state(), "idle");

    // Start a transition, then cancel it with set_state.
    machine
        .begin_transition("speaking".into(), 2.0, Easing::Linear)
        .expect("begin");
    assert!(machine.transition().is_some());

    machine.set_state("speaking".into()).expect("set_state");
    assert_eq!(machine.current_state(), "speaking");
    assert!(machine.transition().is_none());
}

#[test]
fn animation_pipeline_end_to_end() {
    // Build a 2-node rig with physics on the child, wire ASM + physics + solver.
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
            bind_rest: Transform2::IDENTITY,
            physics: Some(NodePhysicsParams {
                stiffness: 40.0,
                damping: 10.0,
            }),
        },
    ];
    let rig = Rig::try_new(nodes).expect("rig");
    let node_count = rig.node_count();

    let idle = vec![Transform2::IDENTITY; node_count];
    let speaking = vec![
        Transform2::IDENTITY,
        Transform2::new(Vec2::new(50.0, 0.0), 0.0, Vec2::ONE),
    ];
    let mut poses = HashMap::new();
    poses.insert("idle".into(), idle);
    poses.insert("speaking".into(), speaking);

    let mut machine =
        AnimationStateMachine::try_new(node_count, "idle".into(), poses).expect("machine");
    let mut physics_sim = PhysicsSim::new_for_rig(&rig);

    // Start transition to speaking.
    machine
        .begin_transition("speaking".into(), 1.0, Easing::Linear)
        .expect("begin");

    // Step animation + physics together.
    let dt = 1.0 / 60.0;
    for _ in 0..30 {
        machine.step(dt);
        let animated = machine.sample_locals().expect("sample");
        physics_sim.step_fixed(&rig, dt);
        let display = physics_sim.apply_offsets(&animated);
        let worlds = solve_world_transforms(&rig, &display).expect("solve");
        assert_eq!(worlds.len(), node_count);
        // World transforms must be finite.
        assert!(worlds[1].translation.x.is_finite());
    }
    // After 30 steps (0.5s), we should be ~50% through the blend.
    let animated = machine.sample_locals().expect("sample");
    let blend_x = animated[1].translation.x;
    assert!(blend_x > 20.0 && blend_x < 30.0); // ~50% of 50
}
