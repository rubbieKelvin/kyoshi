//! Egui shell: pick a layer and edit its [`RigLayerDesc`] fields live; [`super::rig_sync`] applies them each frame.

use std::f32::consts::PI;

use avatar_core::rig::LayerRole;
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPrimaryContextPass};

use super::idle::{apply_breathing, apply_eye_blink};
use super::rig_document::RigDocument;

/// Which row in [`RigDocument::model.layers`](RigDocument) is being edited.
#[derive(Resource, Default)]
pub struct EditorUiState {
    pub selected_layer: usize,
    pub last_json_dump: String,
}

pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorUiState>()
            .add_systems(EguiPrimaryContextPass, rig_editor_panel)
            .add_systems(
                Update,
                super::rig_sync::sync_rig_document_to_ecs
                    .before(apply_breathing)
                    .before(apply_eye_blink),
            );
    }
}

fn rig_editor_panel(
    mut contexts: EguiContexts,
    mut document: ResMut<RigDocument>,
    mut ui_state: ResMut<EditorUiState>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let layers_len = document.model.layers.len();
    if layers_len == 0 {
        return;
    }

    if ui_state.selected_layer >= layers_len {
        ui_state.selected_layer = layers_len - 1;
    }

    egui::SidePanel::left("rig_editor")
        .resizable(true)
        .default_width(280.0)
        .show(ctx, |ui| {
            ui.heading("Rig");
            ui.label("Edits apply live; rest pose drives idle animation.");

            ui.horizontal(|ui| {
                ui.label("Layer");
                let ids: Vec<_> = document
                    .model
                    .layers
                    .iter()
                    .map(|l| l.id.0.clone())
                    .collect();
                egui::ComboBox::from_id_salt("layer_pick")
                    .selected_text(
                        ids
                            .get(ui_state.selected_layer)
                            .map(String::as_str)
                            .unwrap_or(""),
                    )
                    .show_ui(ui, |ui| {
                        for (i, id) in ids.iter().enumerate() {
                            ui.selectable_value(&mut ui_state.selected_layer, i, id);
                        }
                    });
            });

            let desc = &mut document.model.layers[ui_state.selected_layer];
            let mut rot_deg = desc.rotation * 180.0 / PI;

            ui.separator();
            ui.label("Transform");
            ui.add(egui::DragValue::new(&mut desc.translation[0]).prefix("tx: "));
            ui.add(egui::DragValue::new(&mut desc.translation[1]).prefix("ty: "));
            if ui
                .add(
                    egui::DragValue::new(&mut rot_deg)
                        .speed(0.5)
                        .prefix("rot °: "),
                )
                .changed()
            {
                desc.rotation = rot_deg * PI / 180.0;
            }
            ui.add(egui::DragValue::new(&mut desc.scale[0]).prefix("sx: "));
            ui.add(egui::DragValue::new(&mut desc.scale[1]).prefix("sy: "));

            ui.separator();
            ui.label("Pivot (0–1, top-left origin)");
            ui.add(
                egui::DragValue::new(&mut desc.pivot[0])
                    .range(0.0..=1.0)
                    .prefix("px: "),
            );
            ui.add(
                egui::DragValue::new(&mut desc.pivot[1])
                    .range(0.0..=1.0)
                    .prefix("py: "),
            );

            ui.separator();
            // Changing role affects idle targets (breathing uses Base; blinking uses Eyes).
            ui.label("Role");
            egui::ComboBox::from_id_salt("layer_role")
                .selected_text(layer_role_label(desc.role))
                .show_ui(ui, |ui| {
                    for &role in all_layer_roles() {
                        ui.selectable_value(&mut desc.role, role, layer_role_label(role));
                    }
                });

            ui.separator();
            if ui.button("Copy rig JSON").clicked() {
                if let Ok(json) = serde_json::to_string_pretty(&document.model) {
                    ui.ctx().copy_text(json.clone());
                    ui_state.last_json_dump = json;
                }
            }

            if !ui_state.last_json_dump.is_empty() {
                ui.collapsing("Last JSON", |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(160.0)
                        .show(ui, |ui| {
                            ui.monospace(&ui_state.last_json_dump);
                        });
                });
            }
        });

    return;
}

fn layer_role_label(role: LayerRole) -> &'static str {
    return match role {
        LayerRole::Generic => "generic",
        LayerRole::Base => "base",
        LayerRole::Head => "head",
        LayerRole::Eyes => "eyes",
        LayerRole::Mouth => "mouth",
        LayerRole::HairBack => "hair_back",
        LayerRole::HairFront => "hair_front",
        LayerRole::Accessory => "accessory",
    };
}

fn all_layer_roles() -> &'static [LayerRole] {
    return &[
        LayerRole::Generic,
        LayerRole::Base,
        LayerRole::Head,
        LayerRole::Eyes,
        LayerRole::Mouth,
        LayerRole::HairBack,
        LayerRole::HairFront,
        LayerRole::Accessory,
    ];
}
