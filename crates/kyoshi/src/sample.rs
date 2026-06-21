//! Hardcoded sample avatar rig and animation states used until `.rsav` loading is implemented.

use kyoshi_core::types::v1::{NodeDefinition, PhysicsDef, RigDefinition, TransformDef};

/// Returns a sample multi-node avatar rig definition with a body, head, hair layers, eyes, and mouth.
pub fn create_sample_rig() -> RigDefinition {
    return RigDefinition {
        version: "1.0".into(),
        nodes: vec![
            // --- Root ---
            NodeDefinition {
                id: "body".into(),
                parent: None,
                asset: Some("body.png".into()),
                transform: TransformDef {
                    x: 0.0,
                    y: 0.0,
                    scale: 1.0,
                },
                physics: None,
            },
            // --- Head & features (children of "body") ---
            NodeDefinition {
                id: "head".into(),
                parent: Some("body".into()),
                asset: Some("head.png".into()),
                transform: TransformDef {
                    x: 0.0,
                    y: -120.0,
                    scale: 1.0,
                },
                physics: None,
            },
            // --- Hair layers (physics enabled for spring motion) ---
            NodeDefinition {
                id: "hair-back".into(),
                parent: Some("head".into()),
                asset: Some("hair_back.png".into()),
                transform: TransformDef {
                    x: 0.0,
                    y: 40.0,
                    scale: 1.0,
                },
                physics: Some(PhysicsDef {
                    enabled: true,
                    stiffness: 0.15,
                    damping: 0.80,
                }),
            },
            NodeDefinition {
                id: "hair-front".into(),
                parent: Some("head".into()),
                asset: Some("hair_front.png".into()),
                transform: TransformDef {
                    x: 0.0,
                    y: -20.0,
                    scale: 1.0,
                },
                physics: Some(PhysicsDef {
                    enabled: true,
                    stiffness: 0.12,
                    damping: 0.70,
                }),
            },
            // --- Face features ---
            NodeDefinition {
                id: "eyes".into(),
                parent: Some("head".into()),
                asset: Some("eyes.png".into()),
                transform: TransformDef {
                    x: 0.0,
                    y: 10.0,
                    scale: 1.0,
                },
                physics: None,
            },
            NodeDefinition {
                id: "mouth".into(),
                parent: Some("head".into()),
                asset: Some("mouth.png".into()),
                transform: TransformDef {
                    x: 0.0,
                    y: 50.0,
                    scale: 1.0,
                },
                physics: None,
            },
            // --- Accessory (child of head, with physics) ---
            NodeDefinition {
                id: "accessory".into(),
                parent: Some("head".into()),
                asset: Some("accessory.png".into()),
                transform: TransformDef {
                    x: 0.0,
                    y: -60.0,
                    scale: 1.0,
                },
                physics: Some(PhysicsDef {
                    enabled: true,
                    stiffness: 0.08,
                    damping: 0.60,
                }),
            },
        ],
    };
}

