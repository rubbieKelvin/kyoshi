use gpui::*;
use gpui_component::h_flex;
use gpui_component::v_flex;

pub fn right_inspector() -> impl IntoElement {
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
        .child(inspector_section("Transform", transform_fields()))
        .child(inspector_section("Physics", physics_fields()))
        .child(inspector_section("Appearance", appearance_fields()))
}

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

fn field_row(label: &str, value: &str) -> impl IntoElement {
    let value = value.to_string();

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
                .child(value),
        )
}

fn transform_fields() -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(field_row("X", "0.0"))
        .child(field_row("Y", "0.0"))
        .child(field_row("Rotation", "0.0°"))
        .child(field_row("Scale X", "1.0"))
        .child(field_row("Scale Y", "1.0"))
}

fn physics_fields() -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(field_row("Stiffness", "0.15"))
        .child(field_row("Damping", "0.80"))
        .child(field_row("Mass", "1.0"))
        .child(field_row("Gravity", "0.0"))
}

fn appearance_fields() -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(field_row("Opacity", "1.0"))
        .child(field_row("Blend Mode", "Normal"))
        .child(field_row("Visible", "true"))
}
