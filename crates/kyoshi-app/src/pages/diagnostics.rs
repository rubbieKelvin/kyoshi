use super::{heading, note};
use crate::format::{level_text, time_text};
use crate::state::AppState;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use kyoshi_core::LogResult;

/// kyoshid's own log, newest first. It isn't tied to a stream, so it lives apart from Sessions.
pub fn diagnostics_page(state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let app = state.read(cx);
    let mut list = v_flex().id("daemon-log-scroll").w_full().min_w_0().flex_1().min_h_0().gap_1().overflow_y_scroll();
    match &app.daemon_log {
        Some(LogResult::DaemonLog { lines }) if !lines.is_empty() => {
            for l in lines.iter().rev() {
                list = list.child(
                    h_flex()
                        .w_full()
                        .gap_3()
                        .items_start()
                        .child(div().w(px(72.0)).flex_none().child(Label::new(time_text(l.at_ms)).secondary("")))
                        .child(div().w(px(48.0)).flex_none().child(Label::new(level_text(l.level))))
                        .child(div().flex_1().min_w_0().child(Label::new(l.message.clone()))),
                );
            }
        }
        Some(_) => list = list.child(note("No log lines yet.")),
        None => list = list.child(note(app.sessions.error.as_deref().unwrap_or("Loading…"))),
    }
    return v_flex()
        .size_full()
        .min_w_0()
        .min_h_0()
        .gap_3()
        .p_6()
        .child(heading("Diagnostics"))
        .child(note("kyoshid's log: info and above, newest first."))
        .child(list);
}
