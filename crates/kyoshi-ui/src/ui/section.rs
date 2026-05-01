//! Section header primitive.
//!
//! Wraps `egui::CollapsingHeader` with a strong-weighted label and a stable id
//! salt so panels can use the same title in multiple places without collision.
//! Returns the inner ui body via the closure so callers can place property
//! rows inside.

use egui::{CollapsingHeader, RichText, Ui};

/// Renders a collapsible section header and yields the body `Ui` to `body_fn`.
///
/// `default_open` controls the first-time state; egui then persists the open
/// state across frames via the header's id salt.
pub fn section_header<R>(
    ui: &mut Ui,
    title: &str,
    default_open: bool,
    body_fn: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let header_response = CollapsingHeader::new(RichText::new(title).strong())
        .id_salt(format!("kyoshi-section-{title}"))
        .default_open(default_open)
        .show(ui, body_fn);
    return header_response.body_returned;
}
