use super::heading;
use crate::format::{obs_line, youtube_line};
use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

const OVERLAYS: [(&str, &str); 5] = [
    ("Chat", "chat"),
    ("To-do list", "todo"),
    ("Notice ticker", "ticker"),
    ("Pomodoro", "pomodoro"),
    ("Mascot", "mascot"),
];

pub fn overlay_url(port: u16, name: &str) -> String {
    return format!("http://127.0.0.1:{port}/overlay/{name}");
}

fn copy_button(id: impl Into<ElementId>, text: String) -> Button {
    return Button::new(id).label("Copy").ghost().compact().on_click(move |_, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
    });
}

fn url_row(id: &str, label: &str, url: String) -> impl IntoElement {
    return h_flex()
        .w_full()
        .gap_3()
        .items_center()
        .child(div().w(px(130.)).child(Label::new(label.to_string())))
        .child(div().flex_1().child(Label::new(url.clone()).secondary("")))
        .child(copy_button(SharedString::from(format!("copy-{id}")), url));
}

fn status_row(label: &str, value: String, hint: &str) -> impl IntoElement {
    return v_flex()
        .gap_1()
        .child(h_flex().justify_between().gap_4().child(Label::new(label.to_string())).child(Label::new(value)))
        .child(Label::new(hint.to_string()).secondary(""));
}

pub fn settings_page(state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let s = &state.read(cx).snapshot;
    let mut overlays = v_flex().gap_2();
    for (label, name) in OVERLAYS {
        overlays = overlays.child(url_row(name, label, overlay_url(s.info.overlay_port, name)));
    }
    return v_flex()
        .id("settings-scroll")
        .w_full()
        .h_full()
        .min_h_0()
        .overflow_y_scroll()
        .gap_6()
        .p_6()
        .child(Label::new("Settings"))
        .child(
            v_flex()
                .gap_2()
                .child(heading("Overlay URLs"))
                .child(Label::new("Add each as a Browser Source in OBS.").secondary(""))
                .child(overlays),
        )
        .child(
            v_flex()
                .gap_3()
                .child(heading("Accounts and connections"))
                .child(status_row(
                    "YouTube and bot",
                    youtube_line(&s.youtube),
                    "Sign in with `kyoshid auth youtube`, and the bot's own account with `kyoshid auth bot`.",
                ))
                .child(status_row(
                    "OBS",
                    obs_line(&s.obs),
                    "Enable the WebSocket server in OBS, run `kyoshid auth obs`, and set [obs] enabled = true.",
                ))
                .child(h_flex().gap_2().child(copy_button("copy-auth-youtube", "kyoshid auth youtube".into())).child(Label::new("kyoshid auth youtube").secondary("")))
                .child(h_flex().gap_2().child(copy_button("copy-auth-bot", "kyoshid auth bot".into())).child(Label::new("kyoshid auth bot").secondary("")))
                .child(h_flex().gap_2().child(copy_button("copy-auth-obs", "kyoshid auth obs".into())).child(Label::new("kyoshid auth obs").secondary(""))),
        )
        .child(
            v_flex()
                .gap_2()
                .child(heading("Audio input and model"))
                .child(Label::new("Choosing the microphone and the summary model arrives with the voice log.").secondary("")),
        );
}

#[cfg(test)]
mod tests {
    // Not `super::*`: that would import GPUI's own `test` macro over the standard `#[test]`.
    use super::overlay_url;

    #[test]
    fn overlay_urls_use_the_daemons_port() {
        assert_eq!(overlay_url(7878, "chat"), "http://127.0.0.1:7878/overlay/chat");
        assert_eq!(overlay_url(9000, "pomodoro"), "http://127.0.0.1:9000/overlay/pomodoro");
    }
}
