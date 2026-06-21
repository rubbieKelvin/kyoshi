//! Left sidebar: layer hierarchy list with selection, add, and visibility toggle.
//!
//! All state is pre-read by `KyoshiApp` and passed as [`LayerRowData`] values.
//! Callbacks for selection, add, and visibility toggle are passed as closures.

use std::sync::Arc;

use gpui::*;
use gpui_component::button::Button;
use gpui_component::h_flex;
use gpui_component::v_flex;
use gpui_component::Sizable;

use crate::ui::LayerRowData;

/// Sidebar heading + layer list.
pub fn left_sidebar(
    layer_rows: Vec<LayerRowData>,
    on_select: Arc<dyn Fn(kyoshi_core::prelude::NodeIndex, &mut Window, &mut App) + 'static>,
    on_add: Arc<dyn Fn(&mut Window, &mut App) + 'static>,
    on_toggle_visibility: Arc<
        dyn Fn(kyoshi_core::prelude::NodeIndex, &mut Window, &mut App) + 'static,
    >,
) -> impl IntoElement {
    v_flex()
        .size_full()
        .bg(rgb(0x1a1a1a))
        .child(layers_header(on_add))
        .child(div().h(px(1.)).bg(rgb(0x2a2a2a)))
        .child(layers_list(layer_rows, on_select, on_toggle_visibility))
}

/// "LAYERS" label + "Add Layer" button.
fn layers_header(
    on_add: Arc<dyn Fn(&mut Window, &mut App) + 'static>,
) -> impl IntoElement {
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
        .child(Button::new(ElementId::Name(SharedString::from("add-layer")))
            .label("+")
            .small()
            .on_click(move |_event: &ClickEvent, window: &mut Window, cx: &mut App| {
                on_add(window, cx);
            }))
}

/// Scrollable list of layer rows.
fn layers_list(
    layer_rows: Vec<LayerRowData>,
    on_select: Arc<dyn Fn(kyoshi_core::prelude::NodeIndex, &mut Window, &mut App) + 'static>,
    on_toggle_visibility: Arc<
        dyn Fn(kyoshi_core::prelude::NodeIndex, &mut Window, &mut App) + 'static,
    >,
) -> impl IntoElement {
    div()
        .flex_1()
        .children(layer_rows.into_iter().map(|row| {
            let select = on_select.clone();
            let toggle_vis = on_toggle_visibility.clone();
            let ni = row.node_index;
            layer_row(row, select, toggle_vis, ni)
        }))
}

/// A single layer row: indent, visibility dot, name.
fn layer_row(
    row: LayerRowData,
    on_select: Arc<dyn Fn(kyoshi_core::prelude::NodeIndex, &mut Window, &mut App) + 'static>,
    on_toggle_visibility: Arc<
        dyn Fn(kyoshi_core::prelude::NodeIndex, &mut Window, &mut App) + 'static,
    >,
    node_index: kyoshi_core::prelude::NodeIndex,
) -> impl IntoElement {
    let indent_px = px((row.indent_depth as f32) * 16.0);
    let name = row.name;
    let is_selected = row.is_selected;

    let select_cb = on_select.clone();
    let toggle_cb = on_toggle_visibility;

    let mut base = h_flex()
        .id(ElementId::Name(SharedString::from(format!(
            "layer-{}",
            node_index.index()
        ))))
        .pl(indent_px)
        .pr_3()
        .py_1()
        .gap_2()
        .items_center()
        .cursor_pointer()
        // Visibility dot — clicking it toggles visibility.
        .child(
            div()
                .id(ElementId::Name(SharedString::from(format!(
                    "vis-{}",
                    node_index.index()
                ))))
                .w(px(12.))
                .h(px(12.))
                .rounded(px(2.))
                .bg(rgb(0x666666))
                .cursor_pointer()
                .on_click({
                    let cb = toggle_cb.clone();
                    move |_event: &ClickEvent, window: &mut Window, cx: &mut App| {
                        cb(node_index, window, cx);
                    }
                }),
        )
        .child(div().text_sm().text_color(rgb(0xcccccc)).child(name))
        .child(div().ml_auto().text_xs().text_color(rgb(0x555555)));

    if is_selected {
        base = base.bg(rgb(0x2a2a2a));
    } else {
        base = base.hover(|s| s.bg(rgb(0x222222)));
    }

    // Click anywhere on the row to select.
    base.on_click(move |_event: &ClickEvent, window: &mut Window, cx: &mut App| {
        select_cb(node_index, window, cx);
    })
}
