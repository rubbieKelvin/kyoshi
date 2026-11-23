use super::{heading, note, status_tag};
use crate::format::{day_time_text, session_counts, session_name, session_when, spend_text, time_text};
use crate::state::{AppState, SessionTab};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use kyoshi_core::{Command, LogResult, SessionSummary};

/// The transcript search box on the Sessions page.
pub struct SessionsForm {
    pub search: Entity<InputState>,
}

impl SessionsForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        return Self { search: cx.new(|cx| InputState::new(window, cx).placeholder("Search what you said in this stream")) };
    }
}

fn choice(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: bool, on_click: impl Fn(&mut App) + 'static) -> Button {
    let b = Button::new(id).label(label).compact();
    let b = if selected { b } else { b.ghost() };
    return b.on_click(move |_, _, cx| on_click(cx));
}

fn mutate(state: &Entity<AppState>, cx: &mut App, f: impl FnOnce(&mut AppState)) {
    state.update(cx, |s, cx| {
        f(s);
        cx.notify();
    });
}

/// One row per stream, newest first. The open one carries its status so it can't be mistaken for history.
fn session_list(state: &Entity<AppState>, app: &AppState, now_ms: i64, cx: &App) -> impl IntoElement {
    let shown = app.shown_session();
    let mut list = v_flex().id("session-list").w(px(300.0)).flex_none().h_full().min_h_0().gap_1().overflow_y_scroll();
    if app.sessions.sessions.is_empty() {
        list = list.child(note("No streams yet."));
    }
    for s in &app.sessions.sessions {
        let id = s.info.id;
        let st = state.clone();
        let open = s.info.is_open();
        let row = v_flex()
            .id(SharedString::from(format!("session-row-{}", id.0)))
            .w_full()
            .gap_1()
            .p_2()
            .rounded_md()
            .cursor_pointer()
            .when(id == shown, |d| d.bg(cx.theme().accent))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(Label::new(session_name(&s.info))))
                    .when(open, |d| d.child(status_tag(&s.info, now_ms))),
            )
            .child(Label::new(session_when(&s.info, now_ms)).secondary(""))
            .child(Label::new(session_counts(s)).secondary(""))
            .on_click(move |_, _, cx| mutate(&st, cx, |a| a.show_session(if open { None } else { Some(id) })));
        list = list.child(row);
    }
    return list;
}

fn line(time: String, text: String) -> Div {
    return h_flex()
        .w_full()
        .gap_3()
        .items_start()
        .child(div().w(px(104.0)).flex_none().child(Label::new(time).secondary("")))
        .child(div().flex_1().min_w_0().child(Label::new(text)));
}

fn overview(s: &SessionSummary) -> Vec<Div> {
    let mut rows = Vec::new();
    if !s.info.topic.trim().is_empty() {
        rows.push(line("Topic".into(), s.info.topic.clone()));
    }
    rows.push(line("Recap".into(), s.recap.clone().unwrap_or_else(|| "No stream summary was written.".into())));
    rows.push(line("Recorded".into(), format!("{}, {} summaries", session_counts(s), s.summaries)));
    rows.push(line("Cost".into(), format!("{} on summaries, {} YouTube quota units", spend_text(s.spend_micro_usd), s.info.quota_units)));
    for src in &s.info.sources {
        let what = src.title.clone().unwrap_or_else(|| src.live_chat_id.clone());
        rows.push(line("Broadcast".into(), format!("{what} (joined {})", time_text(src.linked_at_ms))));
    }
    return rows;
}

/// Newest first, so a long stream never needs scrolling to its end; search results stay ranked.
fn results(app: &AppState, summary: &SessionSummary) -> Vec<Div> {
    let v = &app.sessions;
    if v.tab == SessionTab::Overview {
        return overview(summary);
    }
    let searching = !v.search.trim().is_empty();
    let Some(data) = &v.data else {
        return vec![div().child(Label::new(v.error.clone().unwrap_or_else(|| "Loading…".into())).secondary(""))];
    };
    let rows: Vec<Div> = match data {
        LogResult::Chat { entries, .. } => entries
            .iter()
            .rev()
            .map(|e| {
                let hidden = if e.hidden { "  (hidden)" } else { "" };
                line(time_text(e.message.published_at_ms), format!("{}: {}{hidden}", e.message.author.name, e.message.text))
            })
            .collect(),
        LogResult::Tasks { todo, .. } => todo
            .tasks
            .iter()
            .map(|t| {
                let mark = if t.done { "done" } else if todo.active == Some(t.id) { "active" } else { "open" };
                line(mark.into(), t.title.clone())
            })
            .collect(),
        LogResult::Transcript { lines } => {
            let mut rows: Vec<_> = lines.iter().map(|l| line(if searching { day_time_text(l.at_ms) } else { time_text(l.at_ms) }, l.text.clone())).collect();
            if !searching {
                rows.reverse();
            }
            rows
        }
        LogResult::Summaries { lines } => lines
            .iter()
            .rev()
            .map(|l| {
                let topics = if l.topics.is_empty() { String::new() } else { format!(" ({})", l.topics.join(", ")) };
                line(time_text(l.at_ms), format!("[{}] {}{}", l.kind, l.text, topics))
            })
            .collect(),
        LogResult::CommandHistory { lines } => lines.iter().rev().map(|l| line(time_text(l.at_ms), format!("{}: {}  ({})", l.user, l.text, l.outcome))).collect(),
        LogResult::Sessions { .. } | LogResult::DaemonLog { .. } => Vec::new(),
    };
    if rows.is_empty() {
        let none = match v.tab {
            SessionTab::Transcript if searching => "Nothing in this stream matches that search.",
            SessionTab::Transcript => "Nothing was transcribed in this stream.",
            SessionTab::Summaries => "No summaries in this stream.",
            SessionTab::Commands => "No commands in this stream.",
            SessionTab::Chat => "No chat in this stream.",
            SessionTab::Tasks => "No tasks in this stream.",
            SessionTab::Overview => "",
        };
        return vec![div().child(Label::new(none).secondary(""))];
    }
    return rows;
}

/// Wipe and delete, for streams that are over. Both take two presses.
fn history_actions(state: &Entity<AppState>, app: &AppState, s: &SessionSummary) -> impl IntoElement {
    let id = s.info.id;
    let v = &app.sessions;
    let (st, st2) = (state.clone(), state.clone());
    let wipe = Button::new("session-wipe")
        .label(if v.wipe_armed { "Click again to wipe" } else { "Wipe voice log" })
        .ghost()
        .compact()
        .on_click(move |_, _, cx| {
            mutate(&st, cx, |a| {
                if a.sessions.wipe_armed {
                    a.sessions.wipe_armed = false;
                    a.send(Command::WipeVoiceLog { session: Some(id) });
                    a.refresh_history();
                } else {
                    a.sessions.wipe_armed = true;
                }
            })
        });
    let delete = Button::new("session-delete")
        .label(if v.delete_armed { "Click again to delete everything" } else { "Delete stream" })
        .danger()
        .compact()
        .on_click(move |_, _, cx| mutate(&st2, cx, |a| a.press_delete_session()));
    return h_flex().gap_2().child(wipe).child(delete);
}

fn detail(state: &Entity<AppState>, form: &Entity<SessionsForm>, app: &AppState, now_ms: i64, cx: &App) -> Div {
    let Some(s) = app.sessions.selected_summary(app.snapshot.session.info.id) else {
        return v_flex().flex_1().child(note("Pick a stream on the left."));
    };
    let mut head = h_flex()
        .w_full()
        .gap_3()
        .items_center()
        .child(heading(&session_name(&s.info)))
        .child(status_tag(&s.info, now_ms))
        .child(div().flex_1().child(Label::new(session_when(&s.info, now_ms)).secondary("")));
    if !s.info.is_open() {
        head = head.child(history_actions(state, app, s));
    }

    let mut tabs = h_flex().gap_2().flex_wrap();
    for tab in SessionTab::ALL {
        let st = state.clone();
        let id = SharedString::from(format!("session-tab-{}", tab.title()));
        tabs = tabs.child(choice(id, tab.title(), tab == app.sessions.tab, move |cx| mutate(&st, cx, |a| a.show_session_tab(tab))));
    }

    let mut col = v_flex().flex_1().min_w_0().h_full().min_h_0().gap_3().child(head);
    if s.info.is_open() {
        col = col.child(note("This is the stream that's open now. Change it on the Overview, Chat and Stream tools pages."));
    }
    col = col.child(tabs);
    if app.sessions.tab == SessionTab::Transcript {
        let search = form.read(cx).search.clone();
        let (st, input) = (state.clone(), search.clone());
        col = col.child(
            h_flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&search)))
                .child(Button::new("session-search").label("Search").compact().on_click(move |_, _, cx| {
                    let text = input.read(cx).value().to_string();
                    mutate(&st, cx, |a| a.search_transcript(text));
                }))
                .child(Button::new("session-search-clear").label("Clear").ghost().compact().on_click({
                    let (st, input) = (state.clone(), search.clone());
                    move |_, window, cx| {
                        input.update(cx, |i, cx| i.set_value("", window, cx));
                        mutate(&st, cx, |a| a.search_transcript(String::new()));
                    }
                })),
        );
    }
    let mut list = v_flex().id("session-detail-scroll").w_full().min_w_0().flex_1().min_h_0().gap_1().overflow_y_scroll();
    for r in results(app, s) {
        list = list.child(r);
    }
    return col.child(list);
}

pub fn sessions_page(state: &Entity<AppState>, form: &Entity<SessionsForm>, cx: &App) -> impl IntoElement {
    let app = state.read(cx);
    let now_ms = crate::shell::now_ms();
    return v_flex()
        .size_full()
        .min_w_0()
        .min_h_0()
        .gap_3()
        .p_6()
        .child(heading("Sessions"))
        .child(note("Every stream and everything recorded in it. Streams stay here after they end."))
        .child(
            h_flex()
                .w_full()
                .flex_1()
                .min_h_0()
                .gap_6()
                .items_start()
                .child(session_list(state, app, now_ms, cx))
                .child(detail(state, form, app, now_ms, cx)),
        );
}
