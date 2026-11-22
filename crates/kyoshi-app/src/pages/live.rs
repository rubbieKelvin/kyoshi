use crate::format::{obs_line, pomodoro_line, quota_line, summary_line, voice_line, youtube_line};
use crate::pages::command_button;
use crate::shell::connection_detail;
use crate::state::AppState;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use kyoshi_core::{Command, VoiceStatus};

fn row(label: &str, value: impl Into<SharedString>) -> impl IntoElement {
    return h_flex()
        .justify_between()
        .gap_4()
        .child(Label::new(label.to_string()).secondary(""))
        .child(Label::new(value));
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
        .w_full()
        .gap_3()
        .p_6()
        .child(Label::new("Live"))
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
        .child(row("Summary", summary_line(&s.summary, crate::shell::now_ms())))
        .child(row("YouTube quota", quota_line(&s.quota)))
        .child(row("Pomodoro", pomodoro_line(&s.pomodoro)))
        .child(row("Mascot", if s.mascot.enabled { "viewers can control it" } else { "kill switch on" }))
        .child(row("To-do", format!("{pending} open, active: {active}")))
        .child(row("Notices", s.notices.len().to_string()))
        .child(row("Chat messages", s.chat.len().to_string()));
}
