use crate::format::{
    carry_over_text, fix_label, health_summary, obs_line, pomodoro_line, quota_line, session_name, session_when, spend_text, summary_line, voice_line,
    youtube_line,
};
use crate::pages::tools::Inputs;
use crate::pages::{command_button, heading, note, status_tag};
use crate::shell::connection_detail;
use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use kyoshi_core::{Command, HealthFix, HealthItem, HealthStatus, SessionStatus, SettingValue, StateSnapshot, VoiceStatus};
use gpui_kit::component::tag::Tag;

fn row(label: &str, value: impl Into<SharedString>) -> impl IntoElement {
    return h_flex()
        .justify_between()
        .gap_4()
        .child(Label::new(label.to_string()).secondary(""))
        .child(Label::new(value));
}

const MIC_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";

fn fix_button(entity: &Entity<AppState>, item: &HealthItem, fix: &HealthFix) -> Button {
    let id = SharedString::from(format!("fix-{}", item.id));
    let label = fix_label(fix);
    let command = match fix {
        HealthFix::SignIn { account } => Some(Command::SignIn { account: *account }),
        HealthFix::RequestMicrophone => Some(Command::RequestMicrophone),
        HealthFix::PrepareSpeech => Some(Command::PrepareSpeech),
        HealthFix::OpenMicrophoneSettings => None,
    };
    let entity = entity.clone();
    return Button::new(id).label(label).compact().on_click(move |_, _, cx| match &command {
        Some(c) => entity.update(cx, |s, cx| {
            s.send(c.clone());
            cx.notify();
        }),
        // Only macOS can grant it, so open the right System Settings pane.
        None => {
            let _ = std::process::Command::new("open").arg(MIC_SETTINGS).spawn();
        }
    });
}

/// What needs attention before going live: tokens, keys, OBS, microphone and speech, each with a fix.
fn health_section(entity: &Entity<AppState>, state: &AppState) -> impl IntoElement {
    let health = &state.snapshot.health;
    let mut items = health.items.clone();
    items.extend(state.local_health());
    let checked = health.checked_at_ms.is_some();
    let again = if health.checking { "Checking…" } else { "Check again" };
    let mut section = v_flex().w_full().gap_2().child(
        h_flex()
            .justify_between()
            .items_center()
            .child(h_flex().gap_3().child(heading("Before you go live")).child(Label::new(health_summary(&items, checked)).secondary("")))
            .child(command_button(entity, "health-check", again, Command::CheckHealth)),
    );
    for item in &items {
        let tag = match item.status {
            HealthStatus::Ok => Tag::success().child("OK"),
            HealthStatus::Warning => Tag::warning().child("Check"),
            HealthStatus::Problem => Tag::danger().child("Fix"),
        };
        let mut row = h_flex()
            .w_full()
            .gap_3()
            .items_center()
            .child(div().w(px(56.0)).flex_none().child(tag))
            .child(div().w(px(170.0)).flex_none().child(Label::new(item.label.clone())))
            .child(div().flex_1().min_w_0().child(Label::new(item.detail.clone().unwrap_or_default()).secondary("")));
        if let Some(fix) = &item.fix {
            row = row.child(fix_button(entity, item, fix));
        }
        section = section.child(row);
    }
    return section;
}

/// Shown when kyoshid isn't running: a button to start the copy that ships beside the app.
fn start_daemon_row(state: &AppState) -> Option<impl IntoElement> {
    if !matches!(state.connection, crate::daemon::Connection::Disconnected { .. }) {
        return None;
    }
    return Some(
        h_flex()
            .w_full()
            .gap_3()
            .items_center()
            .child(Tag::danger().child("kyoshid is not running"))
            .child(Button::new("start-kyoshid").label("Start kyoshid").compact().on_click(|_, _, _| {
                let socket = kyoshi_core::paths::socket_path();
                std::thread::spawn(move || {
                    let _ = crate::launch::ensure_daemon(&socket);
                });
            })),
    );
}

fn wipe_row(entity: &Entity<AppState>, armed: bool) -> impl IntoElement {
    let press = entity.clone();
    let cancel = entity.clone();
    let mut buttons = h_flex().gap_2().child(
        Button::new("wipe-voice-log")
            .label(if armed { "Click again to delete" } else { "Wipe voice log" })
            .ghost()
            .compact()
            .on_click(move |_, _, cx| {
                press.update(cx, |s, cx| {
                    s.press_wipe();
                    cx.notify();
                });
            }),
    );
    if armed {
        buttons = buttons.child(Button::new("wipe-cancel").label("Cancel").ghost().compact().on_click(move |_, _, cx| {
            cancel.update(cx, |s, cx| {
                s.wipe_armed = false;
                cx.notify();
            });
        }));
    }
    return h_flex()
        .justify_between()
        .gap_4()
        .child(Label::new("Delete this stream's transcript and summaries").secondary(""))
        .child(buttons);
}

/// Whether streams start and end by themselves, from the `sessions.auto` setting.
fn auto_sessions(s: &StateSnapshot) -> bool {
    return !s.settings.iter().any(|i| i.key == "sessions.auto" && i.value == SettingValue::Bool(false));
}

/// Sends the title and topic boxes to the daemon; it only stores what changed.
pub fn save_session(state: &Entity<AppState>, inputs: &Inputs, cx: &mut App) {
    let value = |i: &Entity<InputState>| i.read(cx).value().trim().to_string();
    let (title, topic) = (value(&inputs.session_title), value(&inputs.session_topic));
    state.update(cx, |s, cx| {
        let info = &s.snapshot.session.info;
        let title = (title != info.title).then_some(title);
        let topic = (topic != info.topic).then_some(topic);
        if title.is_some() || topic.is_some() {
            s.send(Command::UpdateSession { title, topic });
        }
        cx.notify();
    });
}

fn start_or_end(entity: &Entity<AppState>, state: &AppState) -> impl IntoElement {
    let s = &state.snapshot;
    let auto = auto_sessions(s);
    let live = s.session.info.status == SessionStatus::Live;
    let (button, hint) = if live {
        let press = entity.clone();
        let label = if state.end_armed { "Click again to end the stream" } else { "End stream" };
        let b = Button::new("end-stream").label(label).danger().on_click(move |_, _, cx| {
            press.update(cx, |s, cx| {
                s.press_end();
                cx.notify();
            });
        });
        let hint = if auto {
            "Ends by itself once no live broadcast has been read for the rejoin window (Settings, Sessions)."
        } else {
            "Automatic sessions are off, so this stays live until you end it."
        };
        (b, hint)
    } else {
        let press = entity.clone();
        let b = Button::new("start-stream").label("Start stream").primary().on_click(move |_, _, cx| {
            press.update(cx, |s, cx| {
                s.send(Command::StartSession);
                cx.notify();
            });
        });
        let hint = if auto {
            "Starts by itself when Kyoshi reads your live broadcast's chat. Start it now to begin recording without one."
        } else {
            "Automatic sessions are off: press Start stream when you go live."
        };
        (b, hint)
    };
    return h_flex().w_full().gap_3().items_center().child(button).child(div().flex_1().min_w_0().child(note(hint)));
}

/// The open session: what it is, how to start or end it, and what came over from the last one.
fn session_section(entity: &Entity<AppState>, state: &AppState, inputs: &Inputs, now_ms: i64) -> impl IntoElement {
    let session = &state.snapshot.session;
    let info = &session.info;
    let mut section = v_flex().w_full().gap_3().child(
        h_flex()
            .gap_3()
            .items_center()
            .child(heading("This stream"))
            .child(status_tag(info, now_ms))
            .child(Label::new(session_name(info)).secondary("")),
    );
    let mut facts = vec![session_when(info, now_ms)];
    facts.extend(info.sources.iter().map(|src| format!("YouTube: {}", src.title.clone().unwrap_or_else(|| src.live_chat_id.clone()))));
    section = section.child(note(&facts.join(" · ")));

    let save = {
        let (st, inputs) = (entity.clone(), inputs.clone());
        Button::new("save-session").label("Save").compact().on_click(move |_, _, cx| save_session(&st, &inputs, cx))
    };
    section = section
        .child(h_flex().w_full().gap_2().items_center().child(div().w(px(56.0)).child(Label::new("Title").secondary(""))).child(div().flex_1().child(Input::new(&inputs.session_title))))
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .items_center()
                .child(div().w(px(56.0)).child(Label::new("Topic").secondary("")))
                .child(div().flex_1().child(Input::new(&inputs.session_topic)))
                .child(save),
        )
        .child(start_or_end(entity, state));

    if let (true, Some(prev)) = (session.can_carry_over(), &session.previous) {
        let what = carry_over_text(prev);
        let from = if prev.title.trim().is_empty() { format!("Stream {}", prev.id) } else { format!("{} {}", prev.id, prev.title) };
        section = section.child(
            h_flex()
                .w_full()
                .gap_3()
                .items_center()
                .child(Tag::warning().child("From last stream"))
                .child(div().flex_1().min_w_0().child(Label::new(format!("{from} left {what}."))))
                .child(command_button(entity, "carry-over", "Carry over", Command::CarryOver)),
        );
    }

    let todo = &session.todo;
    let done = todo.tasks.iter().filter(|t| t.done).count();
    let numbers = format!(
        "{} chat messages · {done}/{} tasks done · {} notices · {} quota units · {} on summaries",
        session.chat.len(),
        todo.tasks.len(),
        session.notices.len(),
        info.quota_units,
        spend_text(session.summary.spend_micro_usd),
    );
    return section.child(note(&numbers));
}

pub fn overview_page(entity: &Entity<AppState>, state: &AppState, inputs: &Inputs, now_ms: i64) -> impl IntoElement {
    let s = &state.snapshot;
    let session = &s.session;
    let active = session
        .todo
        .active
        .and_then(|id| session.todo.tasks.iter().find(|t| t.id == id))
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "none".into());
    let paused = s.voice.status == VoiceStatus::Paused;
    return v_flex()
        .id("overview-scroll")
        .w_full()
        .h_full()
        .min_h_0()
        .overflow_y_scroll()
        .gap_6()
        .p_6()
        .children(start_daemon_row(state))
        .child(session_section(entity, state, inputs, now_ms))
        .child(health_section(entity, state))
        .child(
            v_flex()
                .w_full()
                .gap_3()
                .child(heading("Connections"))
                .child(Label::new(connection_detail(&state.connection)).secondary(""))
                .child(row("YouTube", youtube_line(&s.youtube)))
                .child(row("OBS", obs_line(&s.obs)))
                .child(row("YouTube quota today", quota_line(&s.quota)))
                .child(
                    h_flex()
                        .justify_between()
                        .gap_4()
                        .child(Label::new("Voice log").secondary(""))
                        .child(Label::new(voice_line(&s.voice)))
                        .child(command_button(
                            entity,
                            "voice-pause",
                            if paused { "Resume" } else { "Pause" },
                            Command::SetVoicePaused { paused: !paused },
                        )),
                )
                .child(wipe_row(entity, state.wipe_armed))
                .child(row("Summary", summary_line(&session.summary, now_ms)))
                .child(row("Pomodoro", pomodoro_line(&s.pomodoro)))
                .child(row("Mascot", if s.mascot.enabled { "viewers can control it" } else { "kill switch on" }))
                .child(row("Active task", active)),
        );
}
