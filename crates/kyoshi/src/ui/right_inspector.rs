//! Right inspector panel: shows the selected node's transform and physics.
//!
//! All state is pre-read by the parent and passed as an [`InspectorData`] option.
//! Interactive editing will be added in a follow-up.

use gpui::*;
use gpui_component::h_flex;
use gpui_component::v_flex;

use crate::ui::InspectorData;

/// Top-level inspector: section headers + fields bound to the selected node.
pub fn right_inspector(inspector_data: Option<InspectorData>) -> impl IntoElement {
    v_flex()
        .size_full()
        .bg(rgb(0x1a1a1a))
        .child(
            div()
                .px_3()
                .py_2()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0x666666))
                .child("INSPECTOR"),
        )
        .child(div().h(px(1.)).bg(rgb(0x2a2a2a)))
        .child(inspector_section(
            "Transform",
            transform_fields(inspector_data.clone()),
        ))
        .child(inspector_section(
            "Physics",
            physics_fields(inspector_data.clone()),
        ))
        .child(inspector_section(
            "Appearance",
            appearance_fields(inspector_data.clone()),
        ))
        .child(no_selection_message(inspector_data))
}

/// Section wrapper with a gray title bar.
fn inspector_section(title: &str, children: impl IntoElement) -> impl IntoElement {
    v_flex()
        .child(
            div()
                .px_3()
                .py_1()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0x777777))
                .child(title.to_string()),
        )
        .child(div().px_3().pb_2().child(children))
}

/// Shows a hint when no node is selected.
fn no_selection_message(inspector_data: Option<InspectorData>) -> impl IntoElement {
    if inspector_data.is_some() {
        return div();
    }
    div().px_3().py_4().child(
        div()
            .text_sm()
            .text_color(rgb(0x666666))
            .child("Select a layer to inspect"),
    )
}

/// Read-only row.
fn field_row(label: &str, value: &str) -> impl IntoElement {
    h_flex()
        .gap_2()
        .items_center()
        .child(
            div()
                .w(px(60.))
                .text_xs()
                .text_color(rgb(0x888888))
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .px_2()
                .py_1()
                .rounded(px(4.))
                .bg(rgb(0x252525))
                .text_xs()
                .text_color(rgb(0xaaaaaa))
                .child(value.to_string()),
        )
}

// ---------------------------------------------------------------------------
// Transform fields
// ---------------------------------------------------------------------------

fn transform_fields(inspector_data: Option<InspectorData>) -> impl IntoElement {
    let Some(data) = inspector_data else {
        return v_flex()
            .gap_1()
            .child(field_row("X", "—"))
            .child(field_row("Y", "—"))
            .child(field_row("Rotation", "—"))
            .child(field_row("Scale X", "—"))
            .child(field_row("Scale Y", "—"));
    };

    let t = data.transform;
    v_flex()
        .gap_1()
        .child(field_row("X", &format!("{:.2}", t.translation.x)))
        .child(field_row("Y", &format!("{:.2}", t.translation.y)))
        .child(field_row(
            "Rotation",
            &format!("{:.1}°", t.rotation.to_degrees()),
        ))
        .child(field_row("Scale X", &format!("{:.2}", t.scale.x)))
        .child(field_row("Scale Y", &format!("{:.2}", t.scale.y)))
}

// ---------------------------------------------------------------------------
// Physics fields
// ---------------------------------------------------------------------------

fn physics_fields(inspector_data: Option<InspectorData>) -> impl IntoElement {
    let Some(data) = inspector_data else {
        return v_flex()
            .gap_1()
            .child(field_row("Stiffness", "—"))
            .child(field_row("Damping", "—"));
    };

    let Some(phys) = data.physics else {
        return v_flex()
            .gap_1()
            .child(field_row("Stiffness", "—"))
            .child(field_row("Damping", "—"));
    };

    v_flex()
        .gap_1()
        .child(field_row("Stiffness", &format!("{:.3}", phys.stiffness)))
        .child(field_row("Damping", &format!("{:.3}", phys.damping)))
}

// ---------------------------------------------------------------------------
// Appearance fields
// ---------------------------------------------------------------------------

fn appearance_fields(inspector_data: Option<InspectorData>) -> impl IntoElement {
    let Some(data) = inspector_data else {
        return v_flex().gap_1().child(field_row("Visible", "—"));
    };

    let visible_str = if data.visible { "ON" } else { "OFF" };
    v_flex().gap_1().child(field_row("Visible", visible_str))
}
