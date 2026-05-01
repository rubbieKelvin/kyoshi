//! Tab strip primitive.
//!
//! Renders a horizontal row of selectable labels and writes the chosen tab
//! into a caller-owned `&mut T`. Used by both the viewport's internal view
//! tabs and the bottom panel's Animation / Assets / Log tabs.

use egui::{RichText, Ui};

/// Trait implemented by tab enums so the strip can render them.
pub trait TabKind: Copy + PartialEq {
    /// Human-visible label for the tab button.
    fn label(self) -> &'static str;
}

/// Draws all tabs from `tabs` in order. The currently active tab gets
/// `selectable_label` highlighting; clicking another tab assigns it to
/// `*active`.
pub fn tab_strip<T: TabKind>(ui: &mut Ui, tabs: &[T], active: &mut T) {
    ui.horizontal(|row_ui| {
        row_ui.spacing_mut().item_spacing.x = 4.0;
        for tab in tabs {
            let is_active = *active == *tab;
            let label_text = if is_active {
                RichText::new(tab.label()).strong()
            } else {
                RichText::new(tab.label())
            };
            if row_ui.selectable_label(is_active, label_text).clicked() {
                *active = *tab;
            }
        }
    });
}
