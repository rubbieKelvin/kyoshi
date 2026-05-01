use glam::{Affine2, Vec2};
use kyoshi_core::prelude::*;
use kyoshi_core::types;
use std::collections::HashMap;

fn approx_vec2(a: Vec2, b: Vec2, eps: f32) -> bool {
    return (a - b).length() < eps;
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
    let locals = vec![
        Transform2::IDENTITY.to_affine(),
        Transform2::new(Vec2::new(10.0, 20.0), 0.0, Vec2::ONE).to_affine(),
    ];

    let worlds = solve_world_transforms(&rig, &locals).expect("solve");
    assert_eq!(worlds.len(), 2);
    assert_eq!(worlds[0], Affine2::IDENTITY);
    assert!(approx_vec2(
        worlds[1].translation,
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
    let n = rig.node_count();

    let idle = vec![Transform2::IDENTITY; n];
    let speak = vec![
        Transform2::IDENTITY,
        Transform2::new(Vec2::new(100.0, 0.0), 0.0, Vec2::ONE),
    ];

    let mut poses = HashMap::new();
    poses.insert("idle".into(), idle);
    poses.insert("speaking".into(), speak);

    let mut machine = AnimationStateMachine::try_new(n, "idle".into(), poses).expect("machine");
    machine
        .begin_transition("speaking".into(), 2.0, Easing::Linear)
        .expect("transition");
    machine.step(1.0);

    let blended = machine.sample_locals().expect("sample");
    assert_eq!(blended.len(), n);
    assert!(approx_vec2(blended[0].translation, Vec2::ZERO, 1e-5));
    assert!(approx_vec2(
        blended[1].translation,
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
    let mut sim = PhysicsSim::new_for_rig(&rig);

    sim.impulse_translation(NodeIndex(1), Vec2::new(6.0, 0.0));

    let dt = 1.0 / 60.0;
    let animated_idle = vec![Transform2::IDENTITY; rig.node_count()];
    let mut final_len = 0.0f32;
    for _ in 0..360 {
        sim.step_fixed(&rig, dt);
        let locals = sim.apply_offsets(&animated_idle);
        final_len = locals[1].translation.length();
        assert!(final_len.is_finite());
    }

    assert!(final_len < 0.08);
}

#[test]
fn rig_definition_v1_roundtrips_json() {
    let def = types::v1::RigDefinition {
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

    let json = serde_json::to_string(&def).expect("serialize");
    let back: types::v1::RigDefinition = serde_json::from_str(&json).expect("deserialize");

    assert_eq!(back.version, def.version);
    assert_eq!(back.nodes.len(), 1);
    assert_eq!(back.nodes[0].id, "head");
}
