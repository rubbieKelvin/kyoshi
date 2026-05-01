//! Right side bar: properties for the currently selected node.
//!
//! Layout is Rerun's "Selection" panel: a small breadcrumb header on top, then
//! a vertically stacked list of collapsible property sections. Each section
//! is built from [`property_row`](crate::ui::property_row) so labels line up
//! across rows. The state-machine editor previously rendered here now lives
//! inside the bottom panel.

use egui::{DragValue, RichText, ScrollArea, Ui};
use glam::Vec2;
use kyoshi_core::prelude::{NodePhysicsParams, Transform2};

use crate::editor_session::EditorSession;
use crate::panels::top_bar::breadcrumb_from_selection;
use crate::ui::icons::Icon;
use crate::ui::property_row::property_row;
use crate::ui::section::section_header;

/// Translation drag bound shared by both translation axes.
const TRANSLATION_LIMIT: f32 = 1000.0;
/// Maximum stiffness exposed via the drag value; users can still type larger.
const STIFFNESS_LIMIT: f32 = 200.0;
/// Maximum damping exposed via the drag value.
const DAMPING_LIMIT: f32 = 50.0;
/// Default impulse magnitude used by the test-bounce button.
const TEST_BOUNCE_IMPULSE: f32 = 200.0;

/// Renders the inspector contents.
pub fn show(ui: &mut Ui, session: &mut EditorSession) {
    draw_selection_header(ui, session);
    ui.separator();

    if session.selected_node.is_none() {
        draw_empty_state(ui);
        return;
    }

    ScrollArea::vertical().show(ui, |scroll_ui| {
        draw_identity_section(scroll_ui, session);
        draw_bind_pose_section(scroll_ui, session);
        draw_physics_section(scroll_ui, session);
    });
}

/// Top header strip: caption, breadcrumb, and back button to clear selection.
fn draw_selection_header(ui: &mut Ui, session: &mut EditorSession) {
    ui.horizontal(|row_ui| {
        let back_button_label = format!("{} back", Icon::Back.glyph());
        if row_ui
            .add_enabled(
                session.selected_node.is_some(),
                egui::Button::new(RichText::new(back_button_label).small()),
            )
            .clicked()
        {
            session.select(None);
        }
        row_ui.weak("Selection");
    });
    ui.add_space(2.0);
    ui.label(
        RichText::new(breadcrumb_from_selection(&session.rig, session.selected_node)).strong(),
    );
}

/// Renders the empty-state placeholder shown when no node is selected.
fn draw_empty_state(ui: &mut Ui) {
    ui.add_space(24.0);
    ui.vertical_centered(|center_ui| {
        center_ui.weak(Icon::Node.glyph());
        center_ui.add_space(4.0);
        center_ui.weak("Select a node from the hierarchy.");
    });
}

/// Identity section: name (read-only for now).
fn draw_identity_section(ui: &mut Ui, session: &mut EditorSession) {
    section_header(ui, "Identity", true, |body_ui| {
        let Some(selected_node) = session.selected_node() else {
            return;
        };
        let display_name = selected_node.name.clone();
        property_row(body_ui, "name", |row_ui| {
            row_ui.label(display_name);
        });
    });
}

/// Bind pose section: translation, rotation, scale via DragValues.
fn draw_bind_pose_section(ui: &mut Ui, session: &mut EditorSession) {
    section_header(ui, "Bind pose", true, |body_ui| {
        let Some(selected_node) = session.selected_node_mut() else {
            return;
        };
        draw_transform_editor(body_ui, &mut selected_node.bind_rest);
    });
}

/// Compact transform editor: one drag-value per channel using property rows.
fn draw_transform_editor(ui: &mut Ui, transform: &mut Transform2) {
    property_row(ui, "translation x", |row_ui| {
        row_ui.add(
            DragValue::new(&mut transform.translation.x)
                .range(-TRANSLATION_LIMIT..=TRANSLATION_LIMIT)
                .speed(0.5),
        );
    });
    property_row(ui, "translation y", |row_ui| {
        row_ui.add(
            DragValue::new(&mut transform.translation.y)
                .range(-TRANSLATION_LIMIT..=TRANSLATION_LIMIT)
                .speed(0.5),
        );
    });
    property_row(ui, "rotation", |row_ui| {
        row_ui.add(
            DragValue::new(&mut transform.rotation)
                .range(-std::f32::consts::PI..=std::f32::consts::PI)
                .speed(0.01)
                .suffix(" rad"),
        );
    });
    property_row(ui, "scale x", |row_ui| {
        row_ui.add(
            DragValue::new(&mut transform.scale.x)
                .range(0.05..=4.0)
                .speed(0.01),
        );
    });
    property_row(ui, "scale y", |row_ui| {
        row_ui.add(
            DragValue::new(&mut transform.scale.y)
                .range(0.05..=4.0)
                .speed(0.01),
        );
    });
}

/// Physics section: enable toggle, stiffness/damping rows, test-bounce button.
fn draw_physics_section(ui: &mut Ui, session: &mut EditorSession) {
    section_header(ui, "Physics", true, |body_ui| {
        let mut physics_enabled = match session.selected_node() {
            Some(node) => node.physics.is_some(),
            None => return,
        };

        property_row(body_ui, "spring", |row_ui| {
            if row_ui.checkbox(&mut physics_enabled, "enabled").changed() {
                toggle_physics(session, physics_enabled);
            }
        });

        if let Some(selected_node) = session.selected_node_mut() {
            if let Some(physics_params) = selected_node.physics.as_mut() {
                draw_physics_param_rows(body_ui, physics_params);
            }
        }

        let physics_active = session
            .selected_node()
            .map(|node| node.physics.is_some())
            .unwrap_or(false);
        if physics_active {
            body_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |right_ui| {
                if right_ui.button("Test bounce").clicked() {
                    session.test_bounce_selected(Vec2::new(TEST_BOUNCE_IMPULSE, 0.0));
                }
            });
        }
    });
}

/// Stiffness and damping drag-value rows, only drawn when physics is enabled.
fn draw_physics_param_rows(ui: &mut Ui, physics_params: &mut NodePhysicsParams) {
    property_row(ui, "stiffness", |row_ui| {
        row_ui.add(
            DragValue::new(&mut physics_params.stiffness)
                .range(0.0..=STIFFNESS_LIMIT)
                .speed(0.1),
        );
    });
    property_row(ui, "damping", |row_ui| {
        row_ui.add(
            DragValue::new(&mut physics_params.damping)
                .range(0.0..=DAMPING_LIMIT)
                .speed(0.05),
        );
    });
}

/// Sets the physics block to a default value or clears it.
fn toggle_physics(session: &mut EditorSession, enabled: bool) {
    let Some(selected_node) = session.selected_node_mut() else {
        return;
    };
    if enabled {
        selected_node.physics = Some(NodePhysicsParams {
            stiffness: 40.0,
            damping: 6.0,
        });
    } else {
        selected_node.physics = None;
    }
}
