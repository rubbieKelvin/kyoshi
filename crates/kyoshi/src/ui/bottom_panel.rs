use std::sync::Arc;

use gpui::*;
use gpui_component::h_flex;
use gpui_component::v_flex;

pub const TABS: &[&str] = &["Logs", "Assets", "Console", "History"];

pub fn bottom_panel(
    active_tab: usize,
    on_select: Arc<dyn Fn(usize, &mut Window, &mut App) + 'static>,
) -> impl IntoElement {
    v_flex()
        .size_full()
        .bg(rgb(0x1a1a1a))
        .child(
            h_flex()
                .h(px(32.))
                .px_2()
                .gap_1()
                .items_center()
                .bg(rgb(0x181818))
                .border_b_1()
                .border_color(rgb(0x2a2a2a))
                .children(TABS.iter().enumerate().map(|(i, label)| {
                    let on_select = on_select.clone();
                    let idx = i;
                    tab_button(
                        ElementId::Name(SharedString::from(*label)),
                        label.to_string(),
                        idx == active_tab,
                        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                            on_select(idx, window, cx)
                        },
                    )
                })),
        )
        .child(tab_content(active_tab))
}

fn tab_content(active_tab: usize) -> impl IntoElement {
    let text = match active_tab {
        0 => "Ready.",
        1 => "No assets imported.",
        2 => "Console output will appear here.",
        3 => "No history yet.",
        _ => "",
    };

    div()
        .flex_1()
        .px_3()
        .py_2()
        .child(div().text_sm().text_color(rgb(0x888888)).child(text.to_string()))
}

fn tab_button(
    id: ElementId,
    label: String,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let base = div()
        .id(id)
        .px_3()
        .py_1()
        .rounded(px(4.))
        .cursor_pointer()
        .text_sm()
        .text_color(rgb(0xcccccc))
        .child(label);

    let base = if active {
        base.bg(rgb(0x333333))
    } else {
        base.hover(|s| s.bg(rgb(0x252525)))
    };

    base.on_click(on_click)
}
