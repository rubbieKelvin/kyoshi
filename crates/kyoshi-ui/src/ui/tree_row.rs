//! Tree row primitive.
//!
//! Renders one row inside a hierarchy: indent, optional disclosure triangle,
//! icon glyph, label, and an optional right-aligned weak hint. The row reports
//! whether the disclosure was clicked and whether the row body was clicked so
//! the caller can manage selection / expansion state externally.

use egui::{Color32, RichText, Sense, Ui};

use crate::ui::icons::Icon;

/// Pixels of indent contributed by each tree depth level.
const INDENT_PX_PER_LEVEL: f32 = 12.0;
/// Pixel size of the disclosure triangle / leaf placeholder column.
const DISCLOSURE_COLUMN_WIDTH: f32 = 14.0;

/// Outcome flags returned from rendering a tree row.
#[derive(Debug, Default, Clone, Copy)]
pub struct TreeRowResponse {
    /// True when the row body (icon + label) was clicked this frame.
    pub label_clicked: bool,
    /// True when the disclosure triangle was clicked this frame.
    pub disclosure_clicked: bool,
}

/// Renders one tree row.
///
/// Arguments:
/// - `depth` is the visual nesting level (0 = root).
/// - `has_children` controls whether the disclosure triangle is drawn (vs. an
///   empty placeholder cell that still consumes the same width so labels align).
/// - `is_open` flips the triangle direction.
/// - `icon` is the leading glyph drawn before the label.
/// - `label` is the row's main user-visible text.
/// - `hint` is an optional muted right-aligned suffix (e.g. `phys`, child count).
/// - `is_selected` toggles the highlighted background.
#[allow(clippy::too_many_arguments)]
pub fn tree_row(
    ui: &mut Ui,
    depth: usize,
    has_children: bool,
    is_open: bool,
    icon: Icon,
    label: &str,
    hint: Option<&str>,
    is_selected: bool,
) -> TreeRowResponse {
    let mut response = TreeRowResponse::default();

    ui.horizontal(|row_ui| {
        let indent_px = depth as f32 * INDENT_PX_PER_LEVEL;
        if indent_px > 0.0 {
            draw_indent_guides(row_ui, depth);
            row_ui.add_space(indent_px);
        }

        if has_children {
            let triangle_icon = if is_open {
                Icon::DisclosureOpen
            } else {
                Icon::DisclosureClosed
            };
            let triangle_label =
                egui::Label::new(RichText::new(triangle_icon.glyph()).weak()).sense(Sense::click());
            let triangle_response = row_ui.add_sized(
                [DISCLOSURE_COLUMN_WIDTH, row_ui.spacing().interact_size.y],
                triangle_label,
            );
            if triangle_response.clicked() {
                response.disclosure_clicked = true;
            }
        } else {
            row_ui.add_space(DISCLOSURE_COLUMN_WIDTH);
        }

        // Hint is right-aligned; the selectable row fills all space up to the hint so the
        // selection highlight spans the full row (not just the label text width).
        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |rtl_ui| {
            if let Some(hint_text) = hint {
                rtl_ui.add(egui::Label::new(
                    RichText::new(hint_text)
                        .small()
                        .color(Color32::from_gray(140)),
                ));
            }

            let row_height = rtl_ui.spacing().interact_size.y;
            let fill_width = rtl_ui.available_width().max(0.0);
            let row_response = rtl_ui.add_sized(
                [fill_width, row_height],
                egui::Button::selectable(is_selected, format!("{}  {}", icon.glyph(), label)),
            );

            if row_response.clicked() {
                response.label_clicked = true;
            }
        });
    });

    return response;
}

/// Paints faint vertical guide lines for each indent level.
///
/// We draw them in the gutter that immediately follows so the visual is
/// rendered before content overlays it. The guide is one pixel wide per level,
/// matching Rerun's hairline indent guides.
fn draw_indent_guides(ui: &mut Ui, depth: usize) {
    let painter = ui.painter();
    let row_rect = ui.max_rect();
    let stroke_color = Color32::from_gray(60);
    for level_index in 0..depth {
        let guide_x = row_rect.left() + (level_index as f32 * INDENT_PX_PER_LEVEL) + 4.0;
        let top = egui::pos2(guide_x, row_rect.top());
        let bottom = egui::pos2(guide_x, row_rect.bottom());
        painter.line_segment([top, bottom], egui::Stroke::new(1.0, stroke_color));
    }
}
