pub mod chat;
pub mod live;

use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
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
