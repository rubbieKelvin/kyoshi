//! Left sidebar: layer hierarchy list.
//!
//! Displays every node in the rig, highlights the selected one.
//! All state is pre-read by the parent and passed as [`LayerRowData`] values.

use gpui::*;
use gpui_component::button::Button;
use gpui_component::h_flex;
use gpui_component::v_flex;
use gpui_component::Sizable;

use crate::ui::LayerRowData;

/// Sidebar heading + layer list.
pub fn left_sidebar(layer_rows: Vec<LayerRowData>) -> impl IntoElement {
    v_flex()
        .size_full()
        .bg(rgb(0x1a1a1a))
        .child(layers_header())
        .child(div().h(px(1.)).bg(rgb(0x2a2a2a)))
        .child(layers_list(layer_rows))
}

/// "LAYERS" label + "Add Layer" button.
fn layers_header() -> impl IntoElement {
    h_flex()
        .px_3()
        .py_2()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0x666666))
                .child("LAYERS"),
        )
        .child(
            Button::new(ElementId::Name(SharedString::from("add-layer")))
                .label("+")
                .small(),
        )
}

/// Scrollable list of layer rows.
fn layers_list(layer_rows: Vec<LayerRowData>) -> impl IntoElement {
    div()
        .flex_1()
        .children(layer_rows.into_iter().map(layer_row))
}

/// A single layer row: indent, visibility dot, name.
fn layer_row(row: LayerRowData) -> impl IntoElement {
    let indent_px = px((row.indent_depth as f32) * 16.0);
    let name = row.name;
    let is_selected = row.is_selected;

    let mut base = h_flex()
        .id(ElementId::Name(SharedString::from(format!(
            "layer-{}",
            row.node_index.index()
        ))))
        .pl(indent_px)
        .pr_3()
        .py_1()
        .gap_2()
        .items_center()
        .cursor_pointer()
        .child(
            div()
                .w(px(12.))
                .h(px(12.))
                .rounded(px(2.))
                .bg(rgb(0x666666)),
        )
        .child(div().text_sm().text_color(rgb(0xcccccc)).child(name))
        .child(div().ml_auto().text_xs().text_color(rgb(0x555555)));

    if is_selected {
        base = base.bg(rgb(0x2a2a2a));
    } else {
        base = base.hover(|s| s.bg(rgb(0x222222)));
    }

    base
}
