use gpui::*;
use gpui_component::button::*;
use gpui_component::h_flex;

use crate::ui::avatar_document::AvatarDocument;

/// Top toolbar bar with app name and action buttons.
pub fn toolbar(_document: Entity<AvatarDocument>) -> impl IntoElement {
    h_flex()
        .h(px(40.))
        .px_4()
        .bg(rgb(0x181818))
        .border_b_1()
        .border_color(rgb(0x2a2a2a))
        .items_center()
        .justify_between()
        .child(
            h_flex().gap_3().items_center().child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xffffff))
                    .child("Kyoshi"),
            ),
        )
        .child(
            h_flex().gap_2().items_center().child(
                Button::new(ElementId::Name(SharedString::from("new-avatar")))
                    .label("New Avatar")
                    .primary(),
            ),
        )
}
