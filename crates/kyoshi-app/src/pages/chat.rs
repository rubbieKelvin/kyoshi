use super::command_button;
use crate::format::summarize;
use crate::state::AppState;
use gpui_kit::component::label::Label;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use kyoshi_core::{ChatEntry, Command, ModerationAction, Role};

const SHOWN: usize = 100;

fn role_tag(e: &ChatEntry) -> Option<Tag> {
    return match e.message.author.badges.role() {
        Role::Owner => Some(Tag::warning().child("owner")),
        Role::Moderator => Some(Tag::info().child("mod")),
        Role::Member => Some(Tag::success().child("member")),
        Role::Everyone => None,
    };
}

fn message_row(e: &ChatEntry, pinned: bool, state: &Entity<AppState>) -> impl IntoElement {
    let id = e.message.id.clone();
    let summary = summarize(&e.message);
    let moderate = |action| Command::Moderate { message_id: id.clone(), action };
    let (pin_label, pin_action) = if pinned { ("Unpin", ModerationAction::Unpin) } else { ("Pin", ModerationAction::Pin) };
    let (feature_label, feature_action) = if e.highlighted {
        ("Unfeature", ModerationAction::Unhighlight)
    } else {
        ("Feature", ModerationAction::Highlight)
    };
    let (hide_label, hide_action) = if e.hidden { ("Show", ModerationAction::Unhide) } else { ("Hide", ModerationAction::Hide) };
    let key = |what: &str| SharedString::from(format!("{what}-{id}"));

    let mut line = h_flex().gap_2().items_center().flex_1().min_w_0();
    if let Some(tag) = role_tag(e) {
        line = line.child(tag);
    }
    line = line.child(Label::new(e.message.author.name.clone()));
    if let Some(badge) = summary.badge {
        line = line.child(Tag::primary().child(badge));
    }
    if e.message.is_command() {
        line = line.child(Tag::secondary().child("command"));
    }
    line = line.child(Label::new(summary.text));

    return h_flex()
        .id(key("row"))
        .w_full()
        .gap_2()
        .py_1()
        .items_center()
        .when(e.hidden, |d| d.opacity(0.5))
        .child(line)
        .child(command_button(state, key("pin"), pin_label, moderate(pin_action)))
        .child(command_button(state, key("feature"), feature_label, moderate(feature_action)))
        .child(command_button(state, key("hide"), hide_label, moderate(hide_action)))
        .child(command_button(state, key("delete"), "Delete", Command::DeleteMessage { message_id: id.clone() }));
}

/// Newest messages first, so the feed never needs to scroll to follow the stream.
pub fn chat_page(state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let s = state.read(cx);
    let snapshot = &s.snapshot.session;
    let pinned_text = snapshot
        .pinned
        .as_ref()
        .and_then(|id| snapshot.chat.iter().find(|c| &c.message.id == id))
        .map(|c| format!("Pinned: {}: {}", c.message.author.name, c.message.text));

    let mut rows = v_flex().id("chat-feed").w_full().flex_1().min_h_0().overflow_y_scroll();
    for e in snapshot.chat.iter().rev().take(SHOWN) {
        let pinned = snapshot.pinned.as_deref() == Some(e.message.id.as_str());
        rows = rows.child(message_row(e, pinned, state));
    }
    if snapshot.chat.is_empty() {
        rows = rows.child(Label::new("No chat yet. Messages appear here as they arrive.").secondary(""));
    }

    let header = super::session_header("Chat", &snapshot.info, crate::shell::now_ms());
    let mut page = v_flex().w_full().h_full().gap_2().p_6().child(header);
    if let Some(text) = pinned_text {
        page = page.child(Tag::warning().child(text));
    }
    return page.child(rows);
}
