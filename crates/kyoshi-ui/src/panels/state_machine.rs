//! State-machine editor (now hosted inside the bottom panel's Animation tab).
//!
//! Lets the user add a new animation state, switch which state's pose the
//! inspector edits, and tweak the per-node `Transform2` for the selected node
//! within the active state. Errors raised by `EditorSession` are pushed into
//! the editor log buffer so the Log tab can surface them.

use egui::{DragValue, Ui};
use kyoshi_core::prelude::Transform2;

use crate::editor_session::{EditorSession, LogLevel};
use crate::ui::property_row::property_row;

/// Translation drag bound shared by both translation axes inside the state editor.
const STATE_TRANSLATION_LIMIT: f32 = 1000.0;

/// Renders the state-machine editor block.
pub fn show(ui: &mut Ui, session: &mut EditorSession) {
    ui.strong("Animation states");
    ui.add_space(4.0);

    draw_state_picker(ui, session);
    ui.add_space(4.0);

    draw_new_state_controls(ui, session);
    ui.add_space(8.0);

    draw_active_state_pose_editor(ui, session);
}

/// Combo box selecting which state's pose the inspector edits, plus a remove button.
fn draw_state_picker(ui: &mut Ui, session: &mut EditorSession) {
    let state_ids = session.state_ids_sorted();
    if state_ids.is_empty() {
        ui.label("(no states defined)");
        return;
    }

    ui.horizontal(|row_ui| {
        row_ui.label("editing");
        let active_label = session.active_edit_state.clone();
        egui::ComboBox::from_id_salt("kyoshi-active-state-combo")
            .selected_text(active_label)
            .show_ui(row_ui, |combo_ui| {
                for state_id in &state_ids {
                    combo_ui.selectable_value(
                        &mut session.active_edit_state,
                        state_id.clone(),
                        state_id,
                    );
                }
            });

        let active_state_id = session.active_edit_state.clone();
        if row_ui.button("Remove").clicked() {
            if let Err(message) = session.remove_state(&active_state_id) {
                session.push_log(LogLevel::Error, message);
            }
        }
    });

    ui.weak(format!(
        "runtime current state: {}",
        session.animation.current_state(),
    ));
}

/// Text field plus button for adding a brand-new state seeded from the bind pose.
fn draw_new_state_controls(ui: &mut Ui, session: &mut EditorSession) {
    ui.horizontal(|row_ui| {
        let new_state_buffer = row_ui.data_mut(|data| {
            return data
                .get_temp_mut_or_default::<String>(egui::Id::new("kyoshi-new-state-name"))
                .clone();
        });
        let mut working_buffer = new_state_buffer;
        row_ui.add(
            egui::TextEdit::singleline(&mut working_buffer)
                .hint_text("new state name")
                .desired_width(140.0),
        );
        row_ui.data_mut(|data| {
            data.insert_temp(egui::Id::new("kyoshi-new-state-name"), working_buffer.clone());
        });
        if row_ui.button("Add state").clicked() {
            match session.add_state(working_buffer.trim().to_string()) {
                Ok(()) => {
                    row_ui.data_mut(|data| {
                        data.insert_temp(egui::Id::new("kyoshi-new-state-name"), String::new());
                    });
                }
                Err(message) => {
                    session.push_log(LogLevel::Error, message);
                }
            }
        }
    });
}

/// Property rows that mutate the pose of the selected node inside the active state.
fn draw_active_state_pose_editor(ui: &mut Ui, session: &mut EditorSession) {
    let Some(selected_node_handle) = session.selected_node else {
        ui.weak("(select a node to edit its pose for this state)");
        return;
    };

    let active_state_id = session.active_edit_state.clone();
    let pose_entry = match session.pose_mut(&active_state_id) {
        Ok(entry) => entry,
        Err(error) => {
            ui.colored_label(egui::Color32::RED, format!("pose error: {error:?}"));
            return;
        }
    };
    let Some(node_pose) = pose_entry.get_mut(selected_node_handle.index()) else {
        ui.weak("(selected node out of pose range)");
        return;
    };

    ui.label(format!("pose for state '{active_state_id}'"));
    draw_state_pose_property_rows(ui, node_pose);
}

/// Compact property rows that share the visual style of the inspector.
fn draw_state_pose_property_rows(ui: &mut Ui, transform: &mut Transform2) {
    property_row(ui, "translation x", |row_ui| {
        row_ui.add(
            DragValue::new(&mut transform.translation.x)
                .range(-STATE_TRANSLATION_LIMIT..=STATE_TRANSLATION_LIMIT)
                .speed(0.5),
        );
    });
    property_row(ui, "translation y", |row_ui| {
        row_ui.add(
            DragValue::new(&mut transform.translation.y)
                .range(-STATE_TRANSLATION_LIMIT..=STATE_TRANSLATION_LIMIT)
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
