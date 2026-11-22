pub mod chat;
pub mod commands;
pub mod live;
pub mod logs;
pub mod settings;
pub mod tools;

use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::*;
use kyoshi_core::Command;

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
