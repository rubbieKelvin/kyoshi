use super::heading;
use crate::format::{day_time_text, level_text, stream_label, time_text};
use crate::state::{AppState, LogTab};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use kyoshi_core::LogResult;

/// The search box on the Logs page.
pub struct LogsForm {
    pub search: Entity<InputState>,
}

impl LogsForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        return Self { search: cx.new(|cx| InputState::new(window, cx).placeholder("Search what you said")) };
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

fn tabs(state: &Entity<AppState>, current: LogTab) -> impl IntoElement {
    let mut row = h_flex().gap_2().flex_wrap();
    for tab in LogTab::ALL {
        let st = state.clone();
        row = row.child(choice(SharedString::from(format!("log-tab-{}", tab.title())), tab.title(), tab == current, move |cx| mutate(&st, cx, |s| s.show_log_tab(tab))));
    }
    let st = state.clone();
    return row.child(Button::new("log-refresh").label("Refresh").ghost().compact().on_click(move |_, _, cx| mutate(&st, cx, |s| s.refresh_logs())));
}

fn streams(state: &Entity<AppState>, app: &AppState) -> impl IntoElement {
    let mut row = v_flex().gap_1().child(Label::new("Stream").secondary(""));
    let mut buttons = h_flex().gap_2().flex_wrap();
    let st = state.clone();
    buttons = buttons.child(choice("log-stream-all", "All", app.logs.stream.is_none(), move |cx| mutate(&st, cx, |s| s.show_log_stream(None))));
    for info in &app.logs.streams {
        let st = state.clone();
        let id = info.id.clone();
        let selected = app.logs.stream.as_deref() == Some(info.id.as_str());
        buttons = buttons.child(choice(SharedString::from(format!("log-stream-{}", info.id)), stream_label(info), selected, move |cx| {
            mutate(&st, cx, |s| s.show_log_stream(Some(id.clone())))
        }));
    }
    row = row.child(buttons);
    return row;
}

fn row(time: String, text: String) -> Div {
    return h_flex()
        .w_full()
        .gap_3()
        .items_start()
        .child(div().w(px(104.0)).flex_none().child(Label::new(time).secondary("")))
        .child(div().flex_1().min_w_0().child(Label::new(text)));
}

fn results(app: &AppState) -> Vec<Div> {
    let searching = !app.logs.search.trim().is_empty();
    let Some(data) = &app.logs.data else {
        return vec![div().child(Label::new(app.logs.error.clone().unwrap_or_else(|| "Loading…".into())).secondary(""))];
    };
    // Newest first so the page never needs scrolling to follow the stream; search results stay ranked.
    let rows: Vec<Div> = match data {
        LogResult::Transcript { lines } => {
            let mut v: Vec<_> = lines.iter().map(|l| row(if searching { day_time_text(l.at_ms) } else { time_text(l.at_ms) }, l.text.clone())).collect();
            if !searching {
                v.reverse();
            }
            v
        }
        LogResult::Summaries { lines } => lines
            .iter()
            .rev()
            .map(|l| {
                let topics = if l.topics.is_empty() { String::new() } else { format!(" ({})", l.topics.join(", ")) };
                row(time_text(l.at_ms), format!("[{}] {}{}", l.kind, l.text, topics))
            })
            .collect(),
        LogResult::CommandHistory { lines } => lines.iter().rev().map(|l| row(time_text(l.at_ms), format!("{}: {}  ({})", l.user, l.text, l.outcome))).collect(),
        LogResult::DaemonLog { lines } => lines.iter().rev().map(|l| row(time_text(l.at_ms), format!("{} {}", level_text(l.level), l.message))).collect(),
        LogResult::Streams { .. } => Vec::new(),
    };
    if rows.is_empty() {
        let none = match app.logs.tab {
            LogTab::Transcript if searching => "Nothing matches that search.",
            LogTab::Transcript => "Nothing has been transcribed yet.",
            LogTab::Summaries => "No summaries yet.",
            LogTab::Commands => "No commands yet.",
            LogTab::Daemon => "No log lines in this range.",
        };
        return vec![div().child(Label::new(none).secondary(""))];
    }
    return rows;
}

pub fn logs_page(state: &Entity<AppState>, form: &Entity<LogsForm>, cx: &App) -> impl IntoElement {
    let app = state.read(cx);
    let mut page = v_flex().w_full().min_w_0().gap_3().p_6().child(heading("Logs")).child(tabs(state, app.logs.tab)).child(streams(state, app));
    if app.logs.tab == LogTab::Transcript {
        let search = form.read(cx).search.clone();
        let (st, input) = (state.clone(), search.clone());
        page = page.child(
            h_flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&search)))
                .child(Button::new("log-search").label("Search").compact().on_click(move |_, _, cx| {
                    let text = input.read(cx).value().to_string();
                    mutate(&st, cx, |s| s.search_logs(text));
                }))
                .child(Button::new("log-search-clear").label("Clear").ghost().compact().on_click({
                    let (st, input) = (state.clone(), search.clone());
                    move |_, window, cx| {
                        input.update(cx, |i, cx| i.set_value("", window, cx));
                        mutate(&st, cx, |s| s.search_logs(String::new()));
                    }
                })),
        );
    }
    let app = state.read(cx);
    let mut list = v_flex().id("logs-scroll").w_full().min_w_0().flex_1().min_h_0().gap_1().overflow_y_scroll();
    for r in results(app) {
        list = list.child(r);
    }
    return v_flex().size_full().min_w_0().min_h_0().child(page).child(div().w_full().min_w_0().flex_1().min_h_0().px_6().pb_4().child(list));
}
