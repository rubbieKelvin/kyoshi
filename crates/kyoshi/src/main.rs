//! kyoshi — a desktop application for creating, rigging, and previewing procedural 2D avatars.

mod sample;
mod ui;

use std::sync::Arc;

use gpui::*;
use gpui_component::resizable::*;
use kyoshi_core::prelude::NodeIndex;

use ui::*;

struct KyoshiApp {
    active_bottom_tab: usize,
    document: Entity<AvatarDocument>,
}

impl KyoshiApp {
    /// Advance physics by a tick — called at the start of each render frame.
    fn tick_physics(&mut self, cx: &mut Context<Self>) {
        self.document
            .update(cx, |doc, _doc_cx| doc.tick_physics(1.0 / 60.0));
    }
}

impl Render for KyoshiApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Advance physics once per frame.
        self.tick_physics(cx);

        let active_tab = self.active_bottom_tab;
        let document = self.document.clone();

        // Read data the panels need from the document.
        let layer_rows = self.document.read_with(cx, |doc, _app_cx| {
            doc.rig
                .nodes()
                .iter()
                .enumerate()
                .map(|(array_index, node)| LayerRowData {
                    node_index: NodeIndex(array_index as u32),
                    name: node.name.clone(),
                    indent_depth: compute_indent_depth(
                        doc.rig.nodes(),
                        NodeIndex(array_index as u32),
                    ),
                    is_selected: doc.selected_node == Some(NodeIndex(array_index as u32)),
                })
                .collect::<Vec<_>>()
        });

        let inspector_data = self.document.read_with(cx, |doc, _app_cx| {
            doc.selected_node.map(|ni| InspectorData {
                node_index: ni,
                name: doc.rig.nodes()[ni.index()].name.clone(),
                transform: doc.rig.nodes()[ni.index()].bind_rest,
                physics: doc.rig.nodes()[ni.index()].physics.clone(),
                visible: doc
                    .editor_states
                    .get(ni.index())
                    .map(|s| s.visible)
                    .unwrap_or(true),
            })
        });

        let node_markers: Vec<ViewportNodeData> = self.document.read_with(cx, |doc, _app_cx| {
            let transforms = doc.compute_world_transforms();
            doc.rig
                .nodes()
                .iter()
                .enumerate()
                .filter_map(|(array_index, node)| {
                    let visible = doc
                        .editor_states
                        .get(array_index)
                        .map(|s| s.visible)
                        .unwrap_or(true);
                    if !visible {
                        return None;
                    }
                    let world_affine = transforms[array_index];
                    // Decompose the world affine into translation, rotation, scale.
                    let (world_scale, world_rotation, world_translation) =
                        world_affine.to_scale_angle_translation();
                    let sprite = doc.sprite_for_asset(&node.name);
                    Some(ViewportNodeData {
                        name: node.name.clone(),
                        world_x: world_translation.x,
                        world_y: world_translation.y,
                        world_rotation,
                        world_scale: (world_scale.x, world_scale.y),
                        is_selected: doc.selected_node == Some(NodeIndex(array_index as u32)),
                        sprite,
                    })
                })
                .collect()
        });

        let handle = cx.entity().downgrade();
        let on_tab_select: Arc<dyn Fn(usize, &mut Window, &mut App) + 'static> =
            Arc::new(move |idx, _window, cx| {
                if let Some(view) = handle.upgrade() {
                    view.update(cx, |this, cx| {
                        this.active_bottom_tab = idx;
                        cx.notify();
                    });
                }
            });

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x1e1e1e))
            .child(toolbar(document.clone()))
            .child(
                h_resizable("main-workspace")
                    .size(px(760.))
                    .child(
                        resizable_panel()
                            .size(px(220.))
                            .size_range(px(170.)..px(400.))
                            .child(left_sidebar(layer_rows)),
                    )
                    .child(
                        resizable_panel().child(
                            v_resizable("center-area")
                                .size(px(760.))
                                .child(resizable_panel().child(avatar_viewport(node_markers)))
                                .child(
                                    resizable_panel()
                                        .size(px(200.))
                                        .size_range(px(80.)..px(500.))
                                        .child(bottom_panel(active_tab, on_tab_select.clone())),
                                ),
                        ),
                    )
                    .child(
                        resizable_panel()
                            .size(px(260.))
                            .size_range(px(240.)..px(600.))
                            .child(right_inspector(inspector_data)),
                    ),
            )
    }
}

/// Count parent links from a node upward to compute visual indent depth.
fn compute_indent_depth(nodes: &[kyoshi_core::prelude::Node], node_index: NodeIndex) -> usize {
    let mut depth = 0usize;
    let mut cursor = node_index;
    loop {
        let node = &nodes[cursor.index()];
        match node.parent {
            Some(parent) => {
                depth += 1;
                cursor = parent;
            }
            None => break,
        }
    }
    return depth;
}

fn main() {
    Application::new().run(|cx: &mut App| {
        gpui_component::init(cx);
        cx.activate(true);

        // Build the sample document.
        let rig_definition = sample::create_sample_rig();
        let mut document =
            AvatarDocument::from_rig_definition(rig_definition).expect("sample rig is valid");
        // Generate procedural placeholder sprites for each node.
        document.ensure_sprites_loaded();

        let bounds = WindowBounds::centered(size(px(1280.), px(800.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(bounds),
                ..Default::default()
            },
            |_window: &mut Window, cx: &mut App| {
                let doc_entity = cx.new(|_cx| document);
                cx.new(|_cx: &mut Context<KyoshiApp>| KyoshiApp {
                    active_bottom_tab: 0,
                    document: doc_entity,
                })
            },
        )
        .ok();
    });
}
