use std::sync::Arc;

use gpui::*;
use gpui_component::button::Button;
use gpui_component::h_flex;
use gpui_component::v_flex;
use gpui_component::Sizable;

pub const TABS: &[&str] = &["Logs", "Assets", "Console", "History", "Animation"];

/// Pre-read animation state info for the bottom panel.
pub struct AnimationInfo {
    pub current_state: String,
    pub is_transitioning: bool,
}

pub fn bottom_panel(
    active_tab: usize,
    on_select: Arc<dyn Fn(usize, &mut Window, &mut App) + 'static>,
    anim_info: AnimationInfo,
    on_anim_idle: Arc<dyn Fn(&mut Window, &mut App) + 'static>,
    on_anim_speaking: Arc<dyn Fn(&mut Window, &mut App) + 'static>,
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
        .child(tab_content(active_tab, anim_info, on_anim_idle, on_anim_speaking))
}

fn tab_content(
    active_tab: usize,
    anim_info: AnimationInfo,
    on_idle: Arc<dyn Fn(&mut Window, &mut App) + 'static>,
    on_speaking: Arc<dyn Fn(&mut Window, &mut App) + 'static>,
) -> impl IntoElement {
    if active_tab == 4 {
        // Animation tab.
        let status = if anim_info.is_transitioning {
            "transitioning..."
        } else {
            ""
        };
        return v_flex()
            .gap_2()
            .px_3()
            .py_2()
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0xcccccc))
                    .child(format!("State: {}", anim_info.current_state)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(0x888888))
                    .child(status.to_string()),
            )
            .child(
                h_flex().gap_2().child(
                    Button::new(ElementId::Name(SharedString::from("anim-idle")))
                        .label("Idle")
                        .small()
                        .on_click({
                            let cb = on_idle.clone();
                            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                                cb(window, cx);
                            }
                        }),
                )
                .child(
                    Button::new(ElementId::Name(SharedString::from("anim-speaking")))
                        .label("Speaking")
                        .small()
                        .on_click({
                            let cb = on_speaking.clone();
                            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                                cb(window, cx);
                            }
                        }),
                ),
            )
            .into_any_element();
    }

    // Other tabs — placeholder content.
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
        .into_any_element()
}

fn tab_button(
    id: ElementId,
    label: String,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let base = div()
        .id(id)
        .px_2()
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
