use crate::format::{fix_label, health_summary, obs_line, pomodoro_line, quota_line, summary_line, voice_line, youtube_line};
use crate::pages::command_button;
use crate::shell::connection_detail;
use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use kyoshi_core::{Command, HealthFix, HealthItem, HealthStatus, VoiceStatus};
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
            .child(h_flex().gap_3().child(Label::new("Before you go live")).child(Label::new(health_summary(&items, checked)).secondary("")))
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

pub fn live_page(entity: &Entity<AppState>, state: &AppState) -> impl IntoElement {
    let s = &state.snapshot;
    let active = s
        .todo
        .active
        .and_then(|id| s.todo.tasks.iter().find(|t| t.id == id))
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "none".into());
    let paused = s.voice.status == VoiceStatus::Paused;
    let pending = s.todo.tasks.iter().filter(|t| !t.done).count();
    return v_flex()
        .id("live-scroll")
        .w_full()
        .h_full()
        .min_h_0()
        .overflow_y_scroll()
        .gap_3()
        .p_6()
        .child(Label::new("Live"))
        .children(start_daemon_row(state))
        .child(health_section(entity, state))
        .child(Label::new(connection_detail(&state.connection)).secondary(""))
        .child(row("YouTube", youtube_line(&s.youtube)))
        .child(row("OBS", obs_line(&s.obs)))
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
        .child(row("Summary", summary_line(&s.summary, crate::shell::now_ms())))
        .child(row("YouTube quota", quota_line(&s.quota)))
        .child(row("Pomodoro", pomodoro_line(&s.pomodoro)))
        .child(row("Mascot", if s.mascot.enabled { "viewers can control it" } else { "kill switch on" }))
        .child(row("To-do", format!("{pending} open, active: {active}")))
        .child(row("Notices", s.notices.len().to_string()))
        .child(row("Chat messages", s.chat.len().to_string()));
}
