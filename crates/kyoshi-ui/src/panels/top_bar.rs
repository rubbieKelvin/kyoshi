//! Top bar: brand label, selection breadcrumb, and status pill.
//!
//! Doubles as the application chrome: with the native title bar hidden via
//! [`eframe::NativeOptions`], this row is the user's drag handle for moving
//! the window and a double-click target for toggling maximized state.
//!
//! Pure rendering otherwise: it reads the current selection from
//! [`EditorSession`] and never mutates anything other than the shell layout
//! (and viewport commands triggered by user input).

use egui::{Color32, RichText, Sense, TextStyle, Ui, ViewportCommand};
use kyoshi_core::prelude::{NodeIndex, Rig};

use crate::editor_session::EditorSession;
use crate::ui::icons::Icon;

/// Pixels reserved on the left for the macOS traffic-light controls. The
/// stoplight cluster sits at roughly x=12..78 with `with_fullsize_content_view`,
/// so 80px keeps our brand label clear of them.
#[cfg(target_os = "macos")]
const TRAFFIC_LIGHT_PAD_PX: f32 = 80.0;
/// On non-macOS platforms there are no overlaid traffic lights to dodge.
#[cfg(not(target_os = "macos"))]
const TRAFFIC_LIGHT_PAD_PX: f32 = 0.0;

/// Minimum vertical extent of the top bar so the row visually subsumes the
/// title-bar area on macOS and reads as application chrome on every platform.
const TOP_BAR_MIN_HEIGHT_PX: f32 = 28.0;

/// Renders the top bar contents into `ui`.
pub fn show(ui: &mut Ui, session: &mut EditorSession) {
    ui.set_min_height(TOP_BAR_MIN_HEIGHT_PX);

    let drag_region_rect = ui.max_rect();
    install_window_drag_handle(ui, drag_region_rect);

    ui.horizontal_centered(|row_ui| {
        if TRAFFIC_LIGHT_PAD_PX > 0.0 {
            row_ui.add_space(TRAFFIC_LIGHT_PAD_PX);
        }

        row_ui.add(egui::Label::new(
            RichText::new("Kyoshi")
                .text_style(TextStyle::Name("brand".into()))
                .strong(),
        ));
        row_ui.weak("|");
        row_ui.weak(breadcrumb_from_selection(&session.rig, session.selected_node));

        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |right_ui| {
            right_ui.add(egui::Label::new(
                RichText::new(Icon::Settings.glyph()).color(Color32::from_gray(160)),
            ));
            right_ui.add_space(4.0);
            right_ui.add(egui::Label::new(
                RichText::new("Phase 3 preview").small().weak(),
            ));
        });
    });
}

/// Registers a click-and-drag interaction over the top bar so the user can
/// drag the window from any empty area of the bar, and double-click to toggle
/// the maximized state. Child widgets rendered earlier in the row keep their
/// own click handling because egui's hit testing prefers later-painted layers.
fn install_window_drag_handle(ui: &mut Ui, drag_rect: egui::Rect) {
    let drag_id = ui.make_persistent_id("kyoshi-top-bar-drag");
    let drag_response = ui.interact(drag_rect, drag_id, Sense::click_and_drag());

    if drag_response.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    if drag_response.double_clicked() {
        let is_currently_maximized = ui
            .ctx()
            .input(|input_state| input_state.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!is_currently_maximized));
    }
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
