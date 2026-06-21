//! Central application state: owns the rig, physics sim, selection, layer visibility, and sprite cache.

use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec2;
use gpui::*;
use kyoshi_core::prelude::*;
use kyoshi_core::types::v1::RigDefinition;

/// Per-node editor metadata not stored in kyoshi-core's [`Node`].
#[derive(Clone, Debug)]
pub struct NodeEditorState {
    /// Whether this layer is visible in the viewport.
    pub visible: bool,
    /// Whether this layer is locked (non-editable).
    pub locked: bool,
}

/// Build the idle and speaking animation states for a given rig.
///
/// States store **absolute local** transforms. The idle state copies every node's
/// `bind_rest`. The speaking state overrides the mouth (translation offset) and
/// eyes (scale reduction) to simulate a talking expression.
fn build_animation_states(rig: &Rig) -> HashMap<String, Vec<Transform2>> {
    let bind_rests: Vec<Transform2> = rig.nodes().iter().map(|n| n.bind_rest).collect();
    let node_count = bind_rests.len();

    let idle = bind_rests.clone();
    let mut speaking = bind_rests;

    // Mouth (index 5): translate down to simulate open mouth.
    if node_count > 5 {
        speaking[5].translation.y += 25.0;
    }
    // Eyes (index 4): scale y down to simulate squinting.
    if node_count > 4 {
        speaking[4].scale.y = 0.3;
    }

    let mut states = HashMap::new();
    states.insert("idle".into(), idle);
    states.insert("speaking".into(), speaking);
    return states;
}

/// Builds a usable rig from a V1 definition by resolving string parent IDs to [`NodeIndex`] handles.
fn build_rig_from_definition(definition: &RigDefinition) -> Result<Rig, String> {
    // Build an id → array-index lookup
    let id_to_index: HashMap<&str, usize> = definition
        .nodes
        .iter()
        .enumerate()
        .map(|(array_index, nd)| (nd.id.as_str(), array_index))
        .collect();

    let nodes: Vec<Node> = definition
        .nodes
        .iter()
        .map(|nd| {
            let parent_index = nd
                .parent
                .as_deref()
                .and_then(|parent_id| id_to_index.get(parent_id).copied())
                .map(|array_index| NodeIndex(array_index as u32));

            let transform = Transform2::new(
                Vec2::new(nd.transform.x, nd.transform.y),
                0.0,
                Vec2::new(nd.transform.scale, nd.transform.scale),
            );

            let physics_params = nd.physics.as_ref().and_then(|p| {
                if p.enabled {
                    Some(NodePhysicsParams {
                        stiffness: p.stiffness,
                        damping: p.damping,
                    })
                } else {
                    None
                }
            });

            Node {
                name: nd.id.clone(),
                parent: parent_index,
                bind_rest: transform,
                physics: physics_params,
            }
        })
        .collect();

    return Rig::try_new(nodes).map_err(|err| format!("Invalid rig: {:?}", err));
}

/// Central document entity that owns the avatar project state.
pub struct AvatarDocument {
    /// The validated node hierarchy and propagation order.
    pub rig: Rig,
    /// Per-node spring state allocated where physics params exist.
    pub physics_sim: PhysicsSim,
    /// Animation state machine driving pose blending.
    pub anim_state_machine: AnimationStateMachine,
    /// Per-node editor metadata (visibility, locked).
    pub editor_states: Vec<NodeEditorState>,
    /// Currently selected node index, or `None`.
    pub selected_node: Option<NodeIndex>,
    /// Accumulated dt for physics stepping (remainder from the last frame).
    physics_accumulator_secs: f32,
    /// Fixed physics timestep.
    pub physics_dt: f32,
    /// GPU sprite textures keyed by asset filename (from procedural gen or loaded PNGs).
    pub sprite_cache: HashMap<String, Arc<RenderImage>>,
    /// Wall-clock time of last animation tick, or `None` before the first frame.
    anim_last_tick: Option<std::time::Instant>,
}

impl AvatarDocument {
    /// Build a new document from a serialized rig definition.
    ///
    /// Resolves string parent IDs, validates the hierarchy, and allocates
    /// physics sim slots + editor state for every node.
    pub fn from_rig_definition(definition: RigDefinition) -> Result<Self, String> {
        let rig = build_rig_from_definition(&definition)?;
        let node_count = rig.node_count();
        let physics_sim = PhysicsSim::new_for_rig(&rig);
        let editor_states = vec![
            NodeEditorState {
                visible: true,
                locked: false,
            };
            node_count
        ];

        let node_count = rig.node_count();
        let poses = build_animation_states(&rig);
        let anim_state_machine = AnimationStateMachine::try_new(node_count, "idle".into(), poses)
            .map_err(|err| format!("Failed to build animation state machine: {:?}", err))?;

        return Ok(Self {
            rig,
            physics_sim,
            anim_state_machine,
            editor_states,
            selected_node: Some(NodeIndex(0)),
            physics_accumulator_secs: 0.0,
            physics_dt: 1.0 / 60.0,
            sprite_cache: HashMap::new(),
            anim_last_tick: None,
        });
    }

    /// Generate procedural placeholder sprites for every unique asset referenced by the rig.
    ///
    /// Each asset name gets a distinct solid color so all layers are visually distinguishable
    /// in the viewport before real PNGs are imported.
    pub fn ensure_sprites_loaded(&mut self) {
        /// Returns a deterministic hue-based RGB color for a given asset name string.
        fn color_for_asset(name: &str) -> (u8, u8, u8) {
            let palette: [((u8, u8, u8), &[&str]); 8] = [
                ((0xe2, 0x9e, 0x8c), &["body"]),
                ((0xf4, 0xc9, 0x9e), &["head"]),
                ((0x5c, 0x3a, 0x24), &["hair-back", "hair", "hair_front", "hair-front"]),
                ((0x22, 0x22, 0x22), &["eyes"]),
                ((0xc4, 0x4d, 0x4d), &["mouth"]),
                ((0x44, 0x88, 0xcc), &["accessory", "accessory1", "accessory2"]),
                ((0xff, 0xff, 0xff), &["sclera", "white"]),
                ((0xaa, 0x88, 0x66), &[]), // fallback brown
            ];
            let name_lower = name.to_lowercase();
            for ((r, g, b), keywords) in &palette {
                for kw in *keywords {
                    if name_lower.contains(kw) {
                        return (*r, *g, *b);
                    }
                }
            }
            // Fallback: hash-based color for unknown names.
            let hash: u32 = name.bytes().fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
            let r = ((hash >> 16) & 0xff) as u8;
            let g = ((hash >> 8) & 0xff) as u8;
            let b = (hash & 0xff) as u8;
            // Avoid very dark colors.
            let r = r.max(0x40);
            let g = g.max(0x40);
            let b = b.max(0x40);
            return (r, g, b);
        }

        /// Generate a square `Arc<RenderImage>` of `size` pixels filled with a given RGB color.
        fn generate_procedural_sprite(r: u8, g: u8, b: u8, size: u32) -> Arc<RenderImage> {
            let mut buffer: image::ImageBuffer<image::Rgba<u8>, Vec<u8>> =
                image::ImageBuffer::new(size, size);
            for pixel in buffer.pixels_mut() {
                // gpui stores textures as BGRA internally (see Image::to_image_data).
                pixel[0] = b;
                pixel[1] = g;
                pixel[2] = r;
                pixel[3] = 255;
            }
            let frame = image::Frame::new(buffer);
            let render_image = RenderImage::new(smallvec::smallvec![frame]);
            return Arc::new(render_image);
        }

        for node in self.rig.nodes() {
            let asset_key = node.name.clone();
            if self.sprite_cache.contains_key(&asset_key) {
                continue;
            }
            let (r, g, b) = color_for_asset(&asset_key);
            let sprite = generate_procedural_sprite(r, g, b, 128);
            self.sprite_cache.insert(asset_key, sprite);
        }
    }

    /// Look up a sprite from the cache by asset name.
    pub fn sprite_for_asset(&self, asset_name: &str) -> Option<Arc<RenderImage>> {
        return self.sprite_cache.get(asset_name).cloned();
    }

    /// Select a node by index; notify the framework so the UI re-renders.
    pub fn select_node(&mut self, node_index: Option<NodeIndex>, cx: &mut Context<Self>) {
        self.selected_node = node_index;
        cx.notify();
    }

    /// Update the bind/rest transform of a node (used by the inspector).
    pub fn update_node_transform(
        &mut self,
        node_index: NodeIndex,
        new_transform: Transform2,
        cx: &mut Context<Self>,
    ) {
        if let Some(node) = self.rig.node_mut(node_index) {
            node.bind_rest = new_transform;
            cx.notify();
        }
    }

    /// Update physics params for a node.
    pub fn update_node_physics(
        &mut self,
        node_index: NodeIndex,
        physics_params: NodePhysicsParams,
        cx: &mut Context<Self>,
    ) {
        if let Some(node) = self.rig.node_mut(node_index) {
            node.physics = Some(physics_params);
            cx.notify();
        }
    }

    /// Toggle visibility for a node.
    pub fn toggle_node_visibility(&mut self, node_index: NodeIndex, cx: &mut Context<Self>) {
        if let Some(state) = self.editor_states.get_mut(node_index.index()) {
            state.visible = !state.visible;
            cx.notify();
        }
    }

    /// Toggle lock state for a node.
    pub fn toggle_node_locked(&mut self, node_index: NodeIndex, cx: &mut Context<Self>) {
        if let Some(state) = self.editor_states.get_mut(node_index.index()) {
            state.locked = !state.locked;
            cx.notify();
        }
    }

    /// Advance the physics simulation by `dt_secs` using a fixed timestep.
    ///
    /// Call every frame. The remainder is accumulated internally and stepped
    /// when enough time has elapsed.
    pub fn tick_physics(&mut self, dt_secs: f32) {
        if dt_secs <= 0.0 {
            return;
        }
        self.physics_accumulator_secs += dt_secs;
        while self.physics_accumulator_secs >= self.physics_dt {
            self.physics_sim.step_fixed(&self.rig, self.physics_dt);
            self.physics_accumulator_secs -= self.physics_dt;
        }
    }

    /// Compute the current display locals (animated pose + physics offsets) and solve world transforms.
    ///
    /// Pipeline: sample animation → apply physics offsets → solve hierarchy.
    pub fn compute_world_transforms(&self) -> Vec<glam::Affine2> {
        let node_count = self.rig.node_count();
        let animated_locals: Vec<Transform2> = self
            .anim_state_machine
            .sample_locals()
            .unwrap_or_else(|_| self.rig.nodes().iter().map(|n| n.bind_rest).collect());
        let display_locals = self.physics_sim.apply_offsets(&animated_locals);
        return solve_world_transforms(&self.rig, &display_locals)
            .unwrap_or_else(|_| vec![glam::Affine2::IDENTITY; node_count]);
    }

    /// Apply an impulse to a physics-enabled node (for testing / interaction).
    pub fn impulse_node(&mut self, node_index: NodeIndex, velocity_delta: Vec2) {
        self.physics_sim
            .impulse_translation(node_index, velocity_delta);
    }

    /// Advance the animation state machine by `dt_secs`.
    ///
    /// Call every frame alongside [`tick_physics`].
    pub fn tick_animation(&mut self, dt_secs: f32) {
        self.anim_state_machine.step(dt_secs);
    }

    /// Begin a smooth transition to the target animation state.
    pub fn play_transition(&mut self, to: String, cx: &mut Context<Self>) {
        let _ = self
            .anim_state_machine
            .begin_transition(to, 0.3, Easing::Smoothstep);
        cx.notify();
    }

    /// Instantly snap to an animation state (no blend).
    pub fn snap_to_state(&mut self, state: String, cx: &mut Context<Self>) {
        let _ = self.anim_state_machine.set_state(state);
        cx.notify();
    }

    /// Return the current animation state name.
    pub fn current_animation_state(&self) -> String {
        return self.anim_state_machine.current_state().clone();
    }

    /// Whether a transition is currently in progress.
    pub fn has_active_transition(&self) -> bool {
        return self.anim_state_machine.transition().is_some();
    }

    /// Compute the real-time delta since the last animation tick.
    pub fn compute_anim_dt(&mut self) -> f32 {
        let now = std::time::Instant::now();
        let dt = self
            .anim_last_tick
            .map(|t| {
                let delta = (now - t).as_secs_f32();
                // Clamp to avoid huge jumps (e.g., after debugging pause).
                delta.min(0.1)
            })
            .unwrap_or(1.0 / 60.0);
        self.anim_last_tick = Some(now);
        return dt;
    }

    /// Rebuild `Rig`, `PhysicsSim`, `anim_state_machine`, and `editor_states` from a new node list.
    ///
    /// Used after topology changes (add / remove / reparent). Validates the new
    /// hierarchy and allocates fresh physics + editor slots.
    fn rebuild_topology(&mut self, new_nodes: Vec<Node>) -> Result<(), String> {
        let new_rig = Rig::try_new(new_nodes).map_err(|err| format!("Invalid rig: {:?}", err))?;
        let new_node_count = new_rig.node_count();
        let new_physics_sim = PhysicsSim::new_for_rig(&new_rig);
        // Preserve existing editor states where possible; extend for new nodes.
        let old_count = self.editor_states.len();
        let mut new_editor_states = Vec::with_capacity(new_node_count);
        for i in 0..new_node_count {
            if i < old_count {
                new_editor_states.push(self.editor_states[i].clone());
            } else {
                new_editor_states.push(NodeEditorState {
                    visible: true,
                    locked: false,
                });
            }
        }
        self.rig = new_rig;
        self.physics_sim = new_physics_sim;
        self.editor_states = new_editor_states;
        // Rebuild animation state machine for the new node count.
        let new_poses = build_animation_states(&self.rig);
        self.anim_state_machine =
            AnimationStateMachine::try_new(self.rig.node_count(), "idle".into(), new_poses)
                .map_err(|err| format!("Failed to rebuild animation states: {:?}", err))?;
        return Ok(());
    }

    /// Add a new root node with default values, rebuild topology, and select it.
    pub fn add_new_node(&mut self, cx: &mut Context<Self>) {
        let layer_number = self.rig.node_count() + 1;
        let name = format!("Layer {}", layer_number);
        // Generate a procedural sprite for the new node.
        let (_r, _g, _b) = {
            let hash: u32 = name
                .bytes()
                .fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
            let r = ((hash >> 16) & 0xff) as u8;
            let g = ((hash >> 8) & 0xff) as u8;
            let b = (hash & 0xff) as u8;
            (r.max(0x40), g.max(0x40), b.max(0x40))
        };
        // Build new node list.
        let mut new_nodes: Vec<Node> = self.rig.nodes().to_vec();
        new_nodes.push(Node {
            name: name.clone(),
            parent: None,
            bind_rest: Transform2::IDENTITY,
            physics: None,
        });
        if let Err(err) = self.rebuild_topology(new_nodes) {
            eprintln!("[M3] add_new_node failed: {}", err);
            return;
        }
        // Ensure a sprite exists for the new node name.
        self.ensure_sprites_loaded();
        let new_index = NodeIndex((self.rig.node_count() - 1) as u32);
        self.select_node(Some(new_index), cx);
    }

    /// Remove a node and all its descendants, then rebuild topology.
    pub fn remove_node(&mut self, node_index: NodeIndex, cx: &mut Context<Self>) {
        let node_count = self.rig.node_count();
        if node_index.index() >= node_count {
            return;
        }
        // Collect descendants via DFS through the current rig.
        let mut removed = vec![false; node_count];
        let mut stack = vec![node_index.index()];
        while let Some(current) = stack.pop() {
            if removed[current] {
                continue;
            }
            removed[current] = true;
            for child_idx in 0..node_count {
                if let Some(parent) = self.rig.nodes()[child_idx].parent {
                    if parent.index() == current && !removed[child_idx] {
                        stack.push(child_idx);
                    }
                }
            }
        }
        // Filter out removed nodes.
        let new_nodes: Vec<Node> = self
            .rig
            .nodes()
            .iter()
            .enumerate()
            .filter(|(i, _)| !removed[*i])
            .map(|(_, node)| node.clone())
            .collect();
        if new_nodes.is_empty() {
            // Don't allow removing all nodes — create a single default root instead.
            let default_node = Node {
                name: "body".into(),
                parent: None,
                bind_rest: Transform2::IDENTITY,
                physics: None,
            };
            if let Err(err) = self.rebuild_topology(vec![default_node]) {
                eprintln!("[M3] remove_node fallback failed: {}", err);
                return;
            }
            self.select_node(Some(NodeIndex(0)), cx);
            return;
        }
        if let Err(err) = self.rebuild_topology(new_nodes) {
            eprintln!("[M3] remove_node failed: {}", err);
            return;
        }
        // Clear selection if the removed node was selected.
        if self.selected_node == Some(node_index) {
            self.select_node(None, cx);
        } else {
            cx.notify();
        }
    }
}
