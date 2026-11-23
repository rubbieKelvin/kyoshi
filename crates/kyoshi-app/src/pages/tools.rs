use super::{command_button, heading};
use crate::format::{clock_text, expires_text, parse_minutes, pomodoro_line};
use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use kyoshi_core::{Command, MascotAction, NoticeMode, PomodoroAction};

/// The text boxes on this page. Their state lives with the shell so it survives switching views.
#[derive(Clone)]
pub struct Inputs {
    pub task: Entity<InputState>,
    pub session_title: Entity<InputState>,
    pub session_topic: Entity<InputState>,
    pub notice: Entity<InputState>,
    pub minutes: Entity<InputState>,
}

impl Inputs {
    pub fn new<T: 'static>(window: &mut Window, cx: &mut Context<T>) -> Self {
        return Self {
            task: cx.new(|cx| InputState::new(window, cx).placeholder("Add a task and press Enter")),
            session_title: cx.new(|cx| InputState::new(window, cx).placeholder("What's this stream called?")),
            session_topic: cx.new(|cx| InputState::new(window, cx).placeholder("What it's about; the summaries use this")),
            notice: cx.new(|cx| InputState::new(window, cx).placeholder("Notice text")),
            minutes: cx.new(|cx| InputState::new(window, cx).placeholder("Minutes to show it (blank: until removed)")),
        };
    }
}

fn take(input: &Entity<InputState>, window: &mut Window, cx: &mut App) -> String {
    let text = input.read(cx).value().trim().to_string();
    if !text.is_empty() {
        input.update(cx, |i, cx| i.set_value("", window, cx));
    }
    return text;
}

pub fn add_task(state: &Entity<AppState>, inputs: &Inputs, window: &mut Window, cx: &mut App) {
    let title = take(&inputs.task, window, cx);
    if title.is_empty() {
        return;
    }
    state.update(cx, |s, cx| {
        s.send(Command::AddTask { title });
        cx.notify();
    });
}

pub fn add_notice(state: &Entity<AppState>, inputs: &Inputs, mode: NoticeMode, window: &mut Window, cx: &mut App) {
    let minutes = inputs.minutes.read(cx).value();
    let duration_secs = match parse_minutes(&minutes) {
        Ok(d) => d,
        Err(e) => {
            state.update(cx, |s, cx| {
                s.last_error = Some(e);
                cx.notify();
            });
            return;
        }
    };
    let text = take(&inputs.notice, window, cx);
    if text.is_empty() {
        return;
    }
    state.update(cx, |s, cx| {
        s.send(Command::AddNotice { text, mode, duration_secs });
        cx.notify();
    });
}

fn todo_section(state: &Entity<AppState>, inputs: &Inputs, cx: &App) -> impl IntoElement {
    let s = state.read(cx);
    let todo = &s.snapshot.session.todo;
    let add = {
        let (st, inputs) = (state.clone(), inputs.clone());
        Button::new("add-task").label("Add").primary().on_click(move |_, window, cx| add_task(&st, &inputs, window, cx))
    };
    let mut rows = v_flex().w_full().gap_1();
    for t in &todo.tasks {
        let active = todo.active == Some(t.id) && !t.done;
        let key = |what: &str| SharedString::from(format!("{what}-task-{}", t.id.0));
        rows = rows.child(
            h_flex()
                .w_full()
                .gap_2()
                .items_center()
                .child(Label::new(if t.done { "✓" } else { "○" }))
                .child(div().flex_1().when(t.done, |d| d.opacity(0.5)).child(Label::new(t.title.clone())))
                .when(active, |d| d.child(Tag::success().child("active")))
                .when(!t.done, |d| d.child(command_button(state, key("done"), "Done", Command::CompleteTask { id: t.id })))
                .when(!t.done && !active, |d| {
                    d.child(command_button(state, key("activate"), "Make active", Command::SetActiveTask { id: Some(t.id) }))
                })
                .child(command_button(state, key("remove"), "Remove", Command::RemoveTask { id: t.id })),
        );
    }
    if todo.tasks.is_empty() {
        rows = rows.child(Label::new("No tasks yet.").secondary(""));
    }
    return v_flex()
        .gap_2()
        .child(heading("To-do list"))
        .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&inputs.task))).child(add))
        .child(rows);
}

fn notices_section(state: &Entity<AppState>, inputs: &Inputs, cx: &App, now_ms: i64) -> impl IntoElement {
    let s = state.read(cx);
    let button = |id: &'static str, label: &'static str, mode: NoticeMode| {
        let (st, inputs) = (state.clone(), inputs.clone());
        Button::new(id).label(label).on_click(move |_, window, cx| add_notice(&st, &inputs, mode, window, cx))
    };
    let mut rows = v_flex().w_full().gap_1();
    for n in &s.snapshot.session.notices {
        let mode = if n.mode == NoticeMode::Scroll { "scroll" } else { "static" };
        rows = rows.child(
            h_flex()
                .w_full()
                .gap_2()
                .items_center()
                .child(Tag::secondary().child(mode))
                .child(div().flex_1().child(Label::new(n.text.clone())))
                .child(Label::new(expires_text(n, now_ms)).secondary(""))
                .child(command_button(state, SharedString::from(format!("rm-notice-{}", n.id.0)), "Remove", Command::RemoveNotice { id: n.id })),
        );
    }
    if s.snapshot.session.notices.is_empty() {
        rows = rows.child(Label::new("No notices on the ticker.").secondary(""));
    }
    return v_flex()
        .gap_2()
        .child(heading("Notice ticker"))
        .child(Input::new(&inputs.notice))
        .child(
            h_flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&inputs.minutes)))
                .child(button("add-scroll", "Add scrolling", NoticeMode::Scroll))
                .child(button("add-static", "Add static", NoticeMode::Static))
                .child(command_button(state, "clear-notices", "Clear all", Command::ClearNotices)),
        )
        .child(rows);
}

fn pomodoro_section(state: &Entity<AppState>, cx: &App, now_ms: i64) -> impl IntoElement {
    let p = &state.read(cx).snapshot.pomodoro;
    let action = |id: &'static str, label: &'static str, a: PomodoroAction| command_button(state, id, label, Command::Pomodoro { action: a });
    return v_flex()
        .gap_2()
        .child(heading("Pomodoro"))
        .child(h_flex().gap_4().items_center().child(Label::new(clock_text(p, now_ms))).child(Label::new(pomodoro_line(p)).secondary("")))
        .child(
            h_flex()
                .gap_2()
                .child(action("pomo-start", "Start", PomodoroAction::Start))
                .child(action("pomo-pause", "Pause", PomodoroAction::Pause))
                .child(action("pomo-skip", "Skip", PomodoroAction::Skip))
                .child(action("pomo-reset", "Reset", PomodoroAction::Reset)),
        );
}

fn mascot_section(state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let enabled = state.read(cx).snapshot.mascot.enabled;
    let test = |id: &'static str, label: &'static str, a: MascotAction| command_button(state, id, label, Command::PlayMascot { action: a });
    let (label, next) = if enabled { ("Turn off", false) } else { ("Turn on", true) };
    return v_flex()
        .gap_2()
        .child(heading("Mascot"))
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(Label::new(if enabled { "Viewers can trigger it from chat." } else { "Kill switch on: chat can't trigger it." }))
                .child(command_button(state, "mascot-switch", label, Command::SetMascotEnabled { enabled: next })),
        )
        .child(
            h_flex()
                .gap_2()
                .child(Label::new("Test:").secondary(""))
                .child(test("mascot-jump", "Jump", MascotAction::Jump))
                .child(test("mascot-wave", "Wave", MascotAction::Wave))
                .child(test("mascot-dance", "Dance", MascotAction::Dance))
                .child(test("mascot-spin", "Spin", MascotAction::Spin))
                .child(test("mascot-sleep", "Sleep", MascotAction::Sleep)),
        );
}

pub fn tools_page(state: &Entity<AppState>, inputs: &Inputs, cx: &App, now_ms: i64) -> impl IntoElement {
    return v_flex()
        .id("tools-scroll")
        .w_full()
        .h_full()
        .min_h_0()
        .overflow_y_scroll()
        .gap_6()
        .p_6()
        .child(super::session_header("Stream tools", &state.read(cx).snapshot.session.info, now_ms))
        .child(todo_section(state, inputs, cx))
        .child(notices_section(state, inputs, cx, now_ms))
        .child(pomodoro_section(state, cx, now_ms))
        .child(mascot_section(state, cx));
}
