use gpui::*;
use gpui_component::h_flex;
use gpui_component::v_flex;

const LAYERS: &[(&str, &str)] = &[
    ("layer-head", "Head"),
    ("layer-body", "Body"),
    ("layer-hair-front", "Hair (Front)"),
    ("layer-hair-back", "Hair (Back)"),
    ("layer-accessory", "Accessory"),
    ("layer-eyes", "Eyes"),
    ("layer-mouth", "Mouth"),
];

pub fn left_sidebar() -> impl IntoElement {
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
                .child("LAYERS"),
        )
        .child(div().h(px(1.)).bg(rgb(0x2a2a2a)))
        .children(LAYERS.iter().map(|(id, label)| {
            layer_item(ElementId::Name(SharedString::from(*id)), label.to_string(), false)
        }))
}

fn layer_item(id: ElementId, label: String, selected: bool) -> impl IntoElement {
    let base = h_flex()
        .id(id)
        .px_3()
        .py_1()
        .gap_2()
        .items_center()
        .cursor_pointer()
        .child(
            div()
                .w(px(12.))
                .h(px(12.))
                .rounded(px(2.))
                .bg(rgb(0x444444)),
        )
        .child(div().text_sm().text_color(rgb(0xcccccc)).child(label));

    if selected {
        base.bg(rgb(0x2a2a2a))
    } else {
        base.hover(|s| s.bg(rgb(0x222222)))
    }
}
