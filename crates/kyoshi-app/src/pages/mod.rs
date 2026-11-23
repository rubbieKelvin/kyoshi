pub mod chat;
pub mod commands;
pub mod diagnostics;
pub mod overview;
pub mod sessions;
pub mod settings;
pub mod tools;

use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use kyoshi_core::{Command, SessionInfo, SessionStatus};

/// A button that sends one command to the daemon when clicked.
pub fn command_button(
    state: &Entity<AppState>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    command: Command,
) -> Button {
    let state = state.clone();
    return Button::new(id).label(label).ghost().compact().on_click(move |_, _, cx| {
        let command = command.clone();
        state.update(cx, |s, cx| {
            s.send(command);
            cx.notify();
        });
    });
}

/// A section title.
pub fn heading(text: &str) -> impl IntoElement {
    return div().font_weight(FontWeight::SEMIBOLD).child(Label::new(text.to_string()));
}

/// A paragraph that wraps instead of stretching the page.
pub fn note(text: &str) -> impl IntoElement {
    return div().w_full().min_w_0().child(Label::new(text.to_string()).secondary(""));
}

/// A tag for a session's status: green while live.
pub fn status_tag(info: &SessionInfo, now_ms: i64) -> Tag {
    let text = crate::format::session_status_text(info, now_ms);
    return match info.status {
        SessionStatus::Live => Tag::success().child(text),
        SessionStatus::Planned => Tag::secondary().child(text),
        SessionStatus::Ended => Tag::secondary().child(text),
    };
}

/// A page title for the pages that act on the open session, naming that session so it's clear where
/// changes go.
pub fn session_header(title: &str, info: &SessionInfo, now_ms: i64) -> impl IntoElement {
    let mut col = v_flex().gap_1().child(
        h_flex()
            .gap_3()
            .items_center()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(Label::new(title.to_string())))
            .child(status_tag(info, now_ms))
            .child(Label::new(crate::format::session_name(info)).secondary("")),
    );
    if info.status == SessionStatus::Planned {
        col = col.child(note("This stream hasn't started yet. What you set up here is ready, and on the overlays, when it does."));
    }
    return col;
}
