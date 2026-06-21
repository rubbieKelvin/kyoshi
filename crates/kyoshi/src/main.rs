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
    viewport: Entity<ViewportCanvas>,
    inspector: Entity<InspectorPanel>,
}

impl KyoshiApp {
    /// Advance physics + animation by one tick — called at the start of each render frame.
    fn tick_simulation(&mut self, cx: &mut Context<Self>) {
        self.document.update(cx, |doc, doc_cx| {
            doc.tick_physics(1.0 / 60.0);
            let anim_dt = doc.compute_anim_dt();
            doc.tick_animation(anim_dt);
            // Suppress unused warning for doc_cx — we don't need it here.
            let _ = doc_cx;
        });
    }
}

impl Render for KyoshiApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Advance physics + animation once per frame.
        self.tick_simulation(cx);

        let active_tab = self.active_bottom_tab;
        let document = self.document.clone();

        // Read layer data for the sidebar.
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

        // Read animation info for the bottom panel.
        let anim_info = self.document.read_with(cx, |doc, _app_cx| AnimationInfo {
            current_state: doc.current_animation_state(),
            is_transitioning: doc.has_active_transition(),
        });

        // Sidebar callbacks.
        let doc_weak = self.document.downgrade();
        let on_layer_select: Arc<dyn Fn(NodeIndex, &mut Window, &mut App) + 'static> =
            Arc::new(move |ni, _window, cx| {
                doc_weak
                    .update(cx, |doc, doc_cx| doc.select_node(Some(ni), doc_cx))
                    .ok();
            });
        let doc_weak2 = self.document.downgrade();
        let on_add_layer: Arc<dyn Fn(&mut Window, &mut App) + 'static> =
            Arc::new(move |_window, cx| {
                doc_weak2
                    .update(cx, |doc, doc_cx| doc.add_new_node(doc_cx))
                    .ok();
            });
        let doc_weak3 = self.document.downgrade();
        let on_toggle_visibility: Arc<dyn Fn(NodeIndex, &mut Window, &mut App) + 'static> =
            Arc::new(move |ni, _window, cx| {
                doc_weak3
                    .update(cx, |doc, doc_cx| doc.toggle_node_visibility(ni, doc_cx))
                    .ok();
            });

        // Animation callbacks.
        let doc_weak4 = self.document.downgrade();
        let on_anim_idle: Arc<dyn Fn(&mut Window, &mut App) + 'static> =
            Arc::new(move |_window, cx| {
                doc_weak4
                    .update(cx, |doc, doc_cx| doc.snap_to_state("idle".into(), doc_cx))
                    .ok();
            });
        let doc_weak5 = self.document.downgrade();
        let on_anim_speaking: Arc<dyn Fn(&mut Window, &mut App) + 'static> =
            Arc::new(move |_window, cx| {
                doc_weak5
                    .update(cx, |doc, doc_cx| {
                        doc.play_transition("speaking".into(), doc_cx)
                    })
                    .ok();
            });

        // Bottom tab selection.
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
                            .child(left_sidebar(
                                layer_rows,
                                on_layer_select,
                                on_add_layer,
                                on_toggle_visibility,
                            )),
                    )
                    .child(
                        resizable_panel().child(
                            v_resizable("center-area")
                                .size(px(760.))
                                .child(resizable_panel().child(self.viewport.clone()))
                                .child(
                                    resizable_panel()
                                        .size(px(200.))
                                        .size_range(px(80.)..px(500.))
                                        .child(bottom_panel(
                                            active_tab,
                                            on_tab_select.clone(),
                                            anim_info,
                                            on_anim_idle,
                                            on_anim_speaking,
                                        )),
                                ),
                        ),
                    )
                    .child(
                        resizable_panel()
                            .size(px(260.))
                            .size_range(px(240.)..px(600.))
                            .child(self.inspector.clone()),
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
            |window: &mut Window, cx: &mut App| {
                let doc_entity = cx.new(|_cx| document);
                let viewport_entity =
                    cx.new(|_cx| ViewportCanvas::new(doc_entity.downgrade()));
                let inspector_entity =
                    cx.new(|_cx| InspectorPanel::new(doc_entity.downgrade()));
                let kyoshi_entity =
                    cx.new(|_cx: &mut Context<KyoshiApp>| KyoshiApp {
                        active_bottom_tab: 0,
                        document: doc_entity,
                        viewport: viewport_entity,
                        inspector: inspector_entity,
                    });
                // gpui-component requires Root as the window's root entity.
                // Wrap KyoshiApp inside Root to satisfy this requirement.
                cx.new(|cx| gpui_component::Root::new(kyoshi_entity, window, cx))
            },
        )
        .ok();
    });
}
