//! Property row primitive.
//!
//! Renders a fixed-width muted label on the left and a caller-defined widget
//! on the right. The fixed label gutter keeps inspector property values lined
//! up across rows, mirroring Rerun's selection-panel layout.

use egui::{Label, RichText, Sense, Ui};

/// Pixel width of the label gutter on the left of every property row.
const LABEL_GUTTER_WIDTH: f32 = 96.0;

/// Renders one labelled row inside a section. The body closure receives a `Ui`
/// already positioned past the label gutter and is expected to add a single
/// widget (slider, drag value, checkbox, etc.).
pub fn property_row<R>(ui: &mut Ui, label: &str, body_fn: impl FnOnce(&mut Ui) -> R) -> R {
    let mut returned: Option<R> = None;
    ui.horizontal(|row_ui| {
        row_ui.add_sized(
            [LABEL_GUTTER_WIDTH, row_ui.spacing().interact_size.y],
            Label::new(RichText::new(label).weak()).sense(Sense::hover()),
        );
        returned = Some(body_fn(row_ui));
    });
    return returned.expect("property_row body always runs");
}
