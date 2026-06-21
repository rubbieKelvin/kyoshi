//! Right inspector panel: shows the selected node's transform and physics with editable fields.
//!
//! `InspectorPanel` is a gpui [`Entity`] so it can own [`InputState`] entities for each field
//! and wire change observers to push edits back to the document.

use gpui::*;
use gpui_component::h_flex;
use gpui_component::input::{Input, InputState};
use gpui_component::v_flex;

use crate::ui::avatar_document::AvatarDocument;

// ---------------------------------------------------------------------------
// Entity
// ---------------------------------------------------------------------------

/// Interactive inspector for the currently selected node.
pub struct InspectorPanel {
    /// Handle to the central document for reading node data and dispatching edits.
    document: WeakEntity<AvatarDocument>,
    /// Which node the input states were last synced for.
    active_node: Option<kyoshi_core::prelude::NodeIndex>,
    /// Whether input states have been set up (first-render guard).
    inputs_created: bool,
    // Input states for editable fields.
    x_input: Option<Entity<InputState>>,
    y_input: Option<Entity<InputState>>,
    rotation_input: Option<Entity<InputState>>,
    scale_x_input: Option<Entity<InputState>>,
    scale_y_input: Option<Entity<InputState>>,
    stiffness_input: Option<Entity<InputState>>,
    damping_input: Option<Entity<InputState>>,
}

impl InspectorPanel {
    /// Create a new inspector bound to the given document.
    pub fn new(document: WeakEntity<AvatarDocument>) -> Self {
        return Self {
            document,
            active_node: None,
            inputs_created: false,
            x_input: None,
            y_input: None,
            rotation_input: None,
            scale_x_input: None,
            scale_y_input: None,
            stiffness_input: None,
            damping_input: None,
        };
    }

    /// Parse a `SharedString` value from an input as f32, returning 0.0 on failure.
    fn parse_f32(value: &SharedString) -> f32 {
        return value.trim().parse::<f32>().unwrap_or(0.0);
    }

    /// Push the current transform field values to the document for the given node.
    fn push_transform(
        &self,
        node_index: kyoshi_core::prelude::NodeIndex,
        cx: &mut Context<InspectorPanel>,
    ) {
        let x = self
            .x_input
            .as_ref()
            .map(|inp| Self::parse_f32(&inp.read(cx).value()))
            .unwrap_or(0.0);
        let y = self
            .y_input
            .as_ref()
            .map(|inp| Self::parse_f32(&inp.read(cx).value()))
            .unwrap_or(0.0);
        let rotation_deg = self
            .rotation_input
            .as_ref()
            .map(|inp| Self::parse_f32(&inp.read(cx).value()))
            .unwrap_or(0.0);
        let scale_x = self
            .scale_x_input
            .as_ref()
            .map(|inp| Self::parse_f32(&inp.read(cx).value()))
            .unwrap_or(1.0);
        let scale_y = self
            .scale_y_input
            .as_ref()
            .map(|inp| Self::parse_f32(&inp.read(cx).value()))
            .unwrap_or(1.0);

        let new_transform = kyoshi_core::prelude::Transform2::new(
            glam::Vec2::new(x, y),
            rotation_deg.to_radians(),
            glam::Vec2::new(scale_x, scale_y),
        );
        self.document
            .update(cx, |doc, doc_cx| {
                doc.update_node_transform(node_index, new_transform, doc_cx)
            })
            .ok();
    }

    /// Push the current physics field values to the document for the given node.
    fn push_physics(
        &self,
        node_index: kyoshi_core::prelude::NodeIndex,
        cx: &mut Context<InspectorPanel>,
    ) {
        let stiffness = self
            .stiffness_input
            .as_ref()
            .map(|inp| Self::parse_f32(&inp.read(cx).value()))
            .unwrap_or(0.15);
        let damping = self
            .damping_input
            .as_ref()
            .map(|inp| Self::parse_f32(&inp.read(cx).value()))
            .unwrap_or(0.80);

        let params = kyoshi_core::prelude::NodePhysicsParams {
            stiffness,
            damping,
        };
        self.document
            .update(cx, |doc, doc_cx| {
                doc.update_node_physics(node_index, params, doc_cx)
            })
            .ok();
    }
}

// ---------------------------------------------------------------------------
// Render
// ---------------------------------------------------------------------------

impl Render for InspectorPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Read the currently selected node from the document.
        let selected_node: Option<kyoshi_core::prelude::NodeIndex> = self
            .document
            .read_with(cx, |doc, _app_cx| doc.selected_node)
            .ok()
            .flatten();

        // Detect selection change.
        let selection_changed = selected_node != self.active_node;
        if selection_changed {
            self.active_node = selected_node;
        }

        // Create input states on first render (needs `window` for InputState::new).
        if !self.inputs_created {
            self.inputs_created = true;
            let default_val = SharedString::from("0.00");
            self.x_input = Some(cx.new(|cx| {
                InputState::new(window, cx).default_value(default_val.clone())
            }));
            self.y_input = Some(cx.new(|cx| {
                InputState::new(window, cx).default_value(default_val.clone())
            }));
            self.rotation_input = Some(cx.new(|cx| {
                InputState::new(window, cx).default_value(default_val.clone())
            }));
            self.scale_x_input = Some(cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(SharedString::from("1.00"))
            }));
            self.scale_y_input = Some(cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(SharedString::from("1.00"))
            }));
            self.stiffness_input = Some(cx.new(|cx| {
                InputState::new(window, cx).default_value(SharedString::from("0.15"))
            }));
            self.damping_input = Some(cx.new(|cx| {
                InputState::new(window, cx).default_value(SharedString::from("0.80"))
            }));

            // Set up observers for each input to push changes to the document.
            // cx.observe signature: |&mut Self, Entity<Observed>, &mut Context<Self>|
            let inputs = vec![
                self.x_input.as_ref().unwrap(),
                self.y_input.as_ref().unwrap(),
                self.rotation_input.as_ref().unwrap(),
                self.scale_x_input.as_ref().unwrap(),
                self.scale_y_input.as_ref().unwrap(),
            ];
            for inp in inputs {
                let _ = cx.observe(
                    inp,
                    |this: &mut InspectorPanel,
                     _observed: Entity<InputState>,
                     cx: &mut Context<InspectorPanel>| {
                        let ni = this.active_node;
                        if let Some(ni) = ni {
                            this.push_transform(ni, cx);
                        }
                    },
                );
            }

            let phys_inputs = vec![
                self.stiffness_input.as_ref().unwrap(),
                self.damping_input.as_ref().unwrap(),
            ];
            for inp in phys_inputs {
                let _ = cx.observe(
                    inp,
                    |this: &mut InspectorPanel,
                     _observed: Entity<InputState>,
                     cx: &mut Context<InspectorPanel>| {
                        let ni = this.active_node;
                        if let Some(ni) = ni {
                            this.push_physics(ni, cx);
                        }
                    },
                );
            }
        }

        // Sync input values when selection changes.
        if selection_changed {
            if let Some(ni) = selected_node {
                let data = self
                    .document
                    .read_with(cx, |doc, _app_cx| {
                        if ni.index() >= doc.rig.node_count() {
                            return None;
                        }
                        let physics = doc.rig.nodes()[ni.index()].physics.clone();
                        let transform = doc.rig.nodes()[ni.index()].bind_rest;
                        Some((transform, physics))
                    })
                    .ok()
                    .flatten();

                if let Some((transform, physics)) = data {
                    if let Some(ref inp) = self.x_input {
                        inp.update(cx, |state, cx| {
                            state.set_value(
                                SharedString::from(format!("{:.2}", transform.translation.x)),
                                window,
                                cx,
                            );
                        });
                    }
                    if let Some(ref inp) = self.y_input {
                        inp.update(cx, |state, cx| {
                            state.set_value(
                                SharedString::from(format!("{:.2}", transform.translation.y)),
                                window,
                                cx,
                            );
                        });
                    }
                    if let Some(ref inp) = self.rotation_input {
                        inp.update(cx, |state, cx| {
                            state.set_value(
                                SharedString::from(format!("{:.1}", transform.rotation.to_degrees())),
                                window,
                                cx,
                            );
                        });
                    }
                    if let Some(ref inp) = self.scale_x_input {
                        inp.update(cx, |state, cx| {
                            state.set_value(
                                SharedString::from(format!("{:.2}", transform.scale.x)),
                                window,
                                cx,
                            );
                        });
                    }
                    if let Some(ref inp) = self.scale_y_input {
                        inp.update(cx, |state, cx| {
                            state.set_value(
                                SharedString::from(format!("{:.2}", transform.scale.y)),
                                window,
                                cx,
                            );
                        });
                    }
                    if let Some(ref phys) = physics {
                        if let Some(ref inp) = self.stiffness_input {
                            inp.update(cx, |state, cx| {
                                state.set_value(
                                    SharedString::from(format!("{:.3}", phys.stiffness)),
                                    window,
                                    cx,
                                );
                            });
                        }
                        if let Some(ref inp) = self.damping_input {
                            inp.update(cx, |state, cx| {
                                state.set_value(
                                    SharedString::from(format!("{:.3}", phys.damping)),
                                    window,
                                    cx,
                                );
                            });
                        }
                    } else {
                        if let Some(ref inp) = self.stiffness_input {
                            inp.update(cx, |state, cx| {
                                state.set_value(SharedString::from("—"), window, cx);
                            });
                        }
                        if let Some(ref inp) = self.damping_input {
                            inp.update(cx, |state, cx| {
                                state.set_value(SharedString::from("—"), window, cx);
                            });
                        }
                    }
                }
            }
        }

        // -------------------------------------------------------------------
        // Build the UI
        // -------------------------------------------------------------------

        v_flex()
            .size_full()
            .bg(rgb(0x1a1a1a))
            .child(
                div()
                    .px_3()
                    .py_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0x666666))
                    .child("INSPECTOR"),
            )
            .child(div().h(px(1.)).bg(rgb(0x2a2a2a)))
            .child(inspector_section("Transform", {
                v_flex()
                    .gap_1()
                    .child(field_row(
                        "X",
                        self.x_input.as_ref().map(|inp| Input::new(inp)),
                    ))
                    .child(field_row(
                        "Y",
                        self.y_input.as_ref().map(|inp| Input::new(inp)),
                    ))
                    .child(field_row(
                        "Rot°",
                        self.rotation_input
                            .as_ref()
                            .map(|inp| Input::new(inp)),
                    ))
                    .child(field_row(
                        "Scale X",
                        self.scale_x_input
                            .as_ref()
                            .map(|inp| Input::new(inp)),
                    ))
                    .child(field_row(
                        "Scale Y",
                        self.scale_y_input
                            .as_ref()
                            .map(|inp| Input::new(inp)),
                    ))
            }))
            .child(inspector_section("Physics", {
                v_flex()
                    .gap_1()
                    .child(field_row(
                        "Stiffness",
                        self.stiffness_input
                            .as_ref()
                            .map(|inp| Input::new(inp)),
                    ))
                    .child(field_row(
                        "Damping",
                        self.damping_input
                            .as_ref()
                            .map(|inp| Input::new(inp)),
                    ))
            }))
            .child(inspector_section("Appearance", {
                v_flex().gap_1().child(field_row(
                    "Visible",
                    selected_node.map(|_ni| {
                        div()
                            .text_xs()
                            .text_color(rgb(0x88cc88))
                            .child("ON")
                            .into_any_element()
                    }),
                ))
            }))
            .child(no_selection_message(selected_node))
    }
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

/// Section wrapper with a gray title bar.
fn inspector_section(title: &str, children: impl IntoElement) -> impl IntoElement {
    v_flex()
        .child(
            div()
                .px_3()
                .py_1()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0x777777))
                .child(title.to_string()),
        )
        .child(div().px_3().pb_2().child(children))
}

/// Shows a hint when no node is selected.
fn no_selection_message(selected: Option<kyoshi_core::prelude::NodeIndex>) -> impl IntoElement {
    if selected.is_some() {
        return div();
    }
    div().px_3().py_4().child(
        div()
            .text_sm()
            .text_color(rgb(0x666666))
            .child("Select a layer to inspect"),
    )
}

/// Labeled input row.
fn field_row(label: &str, input: Option<impl IntoElement>) -> impl IntoElement {
    h_flex()
        .gap_2()
        .items_center()
        .child(
            div()
                .w(px(55.))
                .text_xs()
                .text_color(rgb(0x888888))
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .child(input.map(|el| el.into_any_element()).unwrap_or_else(|| {
                    div()
                        .px_2()
                        .py_1()
                        .rounded(px(4.))
                        .bg(rgb(0x252525))
                        .text_xs()
                        .text_color(rgb(0xaaaaaa))
                        .child("—")
                        .into_any_element()
                })),
        )
}
