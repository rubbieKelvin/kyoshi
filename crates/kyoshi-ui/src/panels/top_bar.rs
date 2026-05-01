//! Top bar: brand label, selection breadcrumb, and status pill.
//!
//! Replaces the inline `Panel::top` block that previously lived in
//! [`crate::lib`]. Pure rendering: it reads the current selection from
//! [`EditorSession`] and never mutates anything other than the shell layout.

use egui::{Color32, RichText, TextStyle, Ui};
use kyoshi_core::prelude::{NodeIndex, Rig};

use crate::editor_session::EditorSession;
use crate::ui::icons::Icon;

/// Renders the top bar contents into `ui`.
pub fn show(ui: &mut Ui, session: &mut EditorSession) {
    ui.horizontal(|row_ui| {
        row_ui.add(
            egui::Label::new(
                RichText::new("Kyoshi")
                    .text_style(TextStyle::Name("brand".into()))
                    .strong(),
            ),
        );
        row_ui.weak("|");
        row_ui.weak(breadcrumb_from_selection(&session.rig, session.selected_node));

        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |right_ui| {
            right_ui.add(egui::Label::new(
                RichText::new(Icon::Settings.glyph())
                    .color(Color32::from_gray(160)),
            ));
            right_ui.add_space(4.0);
            right_ui.add(egui::Label::new(
                RichText::new("Phase 3 preview").small().weak(),
            ));
        });
    });
}

/// Renders a Rerun-style breadcrumb describing the current selection.
///
/// - No selection -> `Untitled`.
/// - Root node -> `<root name>`.
/// - Child node -> `<chain> / <leaf>` walking back up to the root.
pub fn breadcrumb_from_selection(rig: &Rig, selection: Option<NodeIndex>) -> String {
    let Some(selected_node_handle) = selection else {
        return "Untitled".to_string();
    };

    let nodes = rig.nodes();
    let mut chain: Vec<&str> = Vec::new();
    let mut visit_index = selected_node_handle.index();
    let mut hop_safety = 0_usize;
    loop {
        let Some(node) = nodes.get(visit_index) else {
            return "Untitled".to_string();
        };
        chain.push(node.name.as_str());
        match node.parent {
            Some(parent_handle) => {
                visit_index = parent_handle.index();
                hop_safety += 1;
                if hop_safety > nodes.len() {
                    break;
                }
            }
            None => break,
        }
    }
    chain.reverse();
    return chain.join(" / ");
}
