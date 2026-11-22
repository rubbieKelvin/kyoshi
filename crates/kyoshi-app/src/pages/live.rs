use crate::format::{obs_line, pomodoro_line, quota_line, summary_line, voice_line, youtube_line};
use crate::pages::command_button;
use crate::shell::connection_detail;
use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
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
        .child(wipe_row(entity, state.wipe_armed))
        .child(row("Summary", summary_line(&s.summary, crate::shell::now_ms())))
        .child(row("YouTube quota", quota_line(&s.quota)))
        .child(row("Pomodoro", pomodoro_line(&s.pomodoro)))
        .child(row("Mascot", if s.mascot.enabled { "viewers can control it" } else { "kill switch on" }))
        .child(row("To-do", format!("{pending} open, active: {active}")))
        .child(row("Notices", s.notices.len().to_string()))
        .child(row("Chat messages", s.chat.len().to_string()));
}
