//! Layered 2D rig spawned from [`avatar_core::rig::RigModel`] and demo assets.
//!
//! Pivot: [`RigLayerDesc::pivot`] is **texture space** with origin at the top-left, x right, y down
//! (common for art tools). It is converted to Bevy’s [`Anchor`] (origin at sprite center, normalized
//! −0.5..0.5 along each axis from center).

use std::collections::{HashMap, VecDeque};

use avatar_core::rig::{LayerRole, RigLayerDesc, RigLayerId, RigModel};
use bevy::{
    prelude::*,
    sprite::{Anchor, Sprite},
};

use super::rig_components::{EyeBlink, RigLayer, RigLayerRole, RigRestTransform, RigRoot};

pub struct RigScenePlugin;

impl Plugin for RigScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RigSpawnState>()
            // Load the model into the rig spawn state on start
            .add_systems(Startup, enqueue_demo_rig_handles)
            .add_systems(Update, spawn_rig_when_ready);
    }
}

#[derive(Resource)]
struct RigSpawnState {
    /// The avatar model loaded from file
    model: Option<RigModel>,
    /// Image handle keyed by texture path (`RigLayerDesc::texture`).
    handles_by_path: HashMap<String, Handle<Image>>,
    spawned: bool,
}

impl Default for RigSpawnState {
    fn default() -> Self {
        Self {
            model: None,
            handles_by_path: HashMap::new(),
            spawned: false,
        }
    }
}

// TODO: we should load from file once the app reaches a more usable state
fn load_demo_model() -> RigModel {
    const DEMO_JSON: &str = include_str!("../../assets/rig/demo.json");
    return serde_json::from_str(DEMO_JSON).expect("parse embedded demo rig JSON");
}

fn enqueue_demo_rig_handles(mut state: ResMut<RigSpawnState>, asset_server: Res<AssetServer>) {
    let model = load_demo_model();
    let mut handles_by_path = HashMap::new();

    for layer in &model.layers {
        let path = layer.texture.clone();
        handles_by_path
            .entry(path.clone())
            .or_insert_with(|| asset_server.load(path));
    }

    state.model = Some(model);
    state.handles_by_path = handles_by_path;
    state.spawned = false;
}

fn spawn_rig_when_ready(
    mut commands: Commands,
    mut state: ResMut<RigSpawnState>,
    images: Res<Assets<Image>>,
) {
    if state.spawned {
        return;
    }

    let Some(model) = state.model.as_ref() else {
        return;
    };

    for path in state.handles_by_path.keys() {
        let h = state.handles_by_path.get(path).unwrap();

        if images.get(h).is_none() {
            return;
        }
    }

    assert_eq!(
        model.layers.len(),
        bfs_order(model).len(),
        "rig graph should include every layer exactly once"
    );

    spawn_rig_entities(&mut commands, model, &state.handles_by_path);
    state.spawned = true;
}

/// Convert rig pivot `(0–1)` with top-left origin to [`Anchor`] (normalized from sprite center).
fn rig_pivot_to_anchor(px: f32, py: f32) -> Anchor {
    return Anchor::from(Vec2::new(px - 0.5, 0.5 - py));
}

fn spawn_rig_entities(
    commands: &mut Commands,
    model: &RigModel,
    textures: &HashMap<String, Handle<Image>>,
) {
    let by_id: HashMap<String, &RigLayerDesc> =
        model.layers.iter().map(|l| (l.id.0.clone(), l)).collect();

    assert!(
        by_id.contains_key(&model.root.0),
        "rig model root {:?} missing from layers",
        model.root.0
    );

    let order = bfs_order(model);
    let mut id_to_entity: HashMap<String, Entity> = HashMap::new();

    for (stack_index, id) in order.iter().enumerate() {
        let layer = *by_id.get(&id.0).expect("layer in BFS exists");
        let z = stack_index as f32 * 0.25;
        let translation = Vec3::new(layer.translation[0], layer.translation[1], z);
        let transform = Transform {
            translation,
            rotation: Quat::from_rotation_z(layer.rotation),
            scale: Vec3::new(layer.scale[0], layer.scale[1], 1.0),
        };

        let image = textures
            .get(&layer.texture)
            .expect("texture loaded for spawn")
            .clone();

        let anchor = rig_pivot_to_anchor(layer.pivot[0], layer.pivot[1]);

        let mut spawned = commands.spawn((
            transform,
            RigRestTransform(transform),
            RigLayerRole(layer.role),
            Sprite::from_image(image),
            anchor,
            Visibility::Visible,
            RigLayer(layer.id.clone()),
        ));

        // #[require] on Sprite also inserts VisibilityClass, etc. keep explicit visibility clear.

        if let Some(parent_id) = &layer.parent {
            let parent_e = id_to_entity
                .get(&parent_id.0)
                .expect("parent spawned before children");

            spawned.insert(ChildOf(*parent_e));
        } else {
            assert_eq!(layer.id.0, model.root.0, "only root may omit parent");
            spawned.insert(RigRoot);
        }

        if layer.role == LayerRole::Eyes {
            spawned.insert(EyeBlink::new_seeded(stack_index as u32 ^ 0x9E37_79B9));
        }

        id_to_entity.insert(layer.id.0.clone(), spawned.id());
    }
}

/// Returns layer ids in breadth-first (level-order) sequence starting at [`RigModel::root`].
///
/// Spawn must walk the hierarchy in an order where every parent entity already exists before any
/// child gets a [`ChildOf`] link, so we can fill `id_to_entity` as each layer is spawned. BFS
/// guarantees that: root first, then all layers whose parent is root, then the next depth, etc.
///
/// Sibling order matches the order layers appear in [`RigModel::layers`] (each parent’s child list
/// is filled in that iteration order). After traversal, we assert the output length equals
/// `model.layers.len()` so orphans or cycles fail loudly in debug builds.
fn bfs_order(model: &RigModel) -> Vec<RigLayerId> {
    let mut children: HashMap<String, Vec<RigLayerId>> = HashMap::new();

    for layer in &model.layers {
        if let Some(p) = &layer.parent {
            children
                .entry(p.0.clone())
                .or_default()
                .push(layer.id.clone());
        }
    }

    let mut out = Vec::new();
    let mut queue: VecDeque<RigLayerId> = VecDeque::new();

    queue.push_back(model.root.clone());

    while let Some(id) = queue.pop_front() {
        out.push(id.clone());

        if let Some(kids) = children.get(&id.0) {
            for kid in kids {
                queue.push_back(kid.clone());
            }
        }
    }

    assert_eq!(
        out.len(),
        model.layers.len(),
        "orphan layers or cycles in rig hierarchy"
    );

    return out;
}
