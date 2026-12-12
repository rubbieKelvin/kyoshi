use crate::accounts::{AuthState, SecretsState};
use crate::chat::ChatEntry;
use crate::commands::CommandInfo;
use crate::event::Event;
use crate::health::HealthState;
use crate::hud::HudLayout;
use crate::mascot::MascotState;
use crate::obs::ObsState;
use crate::pomodoro::PomodoroState;
use crate::quota::QuotaState;
use crate::session::SessionState;
use crate::settings::SettingInfo;
use crate::theme::Theme;
use crate::voice::VoiceState;
use crate::youtube::YoutubeState;
use serde::{Deserialize, Serialize};

/// Global hotkey bindings such as `ctrl+alt+cmd+d`. The app registers them; an empty string means unbound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyBindings {
    pub tick_task: String,
    pub start_pomodoro: String,
    /// Pauses or resumes the voice log.
    pub toggle_voice: String,
}

impl Default for HotkeyBindings {
    fn default() -> Self {
        return Self {
            tick_task: "ctrl+alt+cmd+d".into(),
            start_pomodoro: "ctrl+alt+cmd+p".into(),
            toggle_voice: "ctrl+alt+cmd+m".into(),
        };
    }
}

/// Facts about the running daemon that clients can't read from its config file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonInfo {
    /// The port the overlay pages and `/ws` are served on, on 127.0.0.1.
    pub overlay_port: u16,
    pub hotkeys: HotkeyBindings,
}

impl Default for DaemonInfo {
    fn default() -> Self {
        return Self {
            overlay_port: 7878,
            hotkeys: HotkeyBindings::default(),
        };
    }
}

/// Full state sent on connect so a reloaded client catches up at once. `session` is everything that
/// belongs to the open session; every other field is shared across sessions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub session: SessionState,
    pub word_filter: Vec<String>,
    pub pomodoro: PomodoroState,
    pub mascot: MascotState,
    pub quota: QuotaState,
    pub obs: ObsState,
    pub youtube: YoutubeState,
    pub voice: VoiceState,
    pub health: HealthState,
    pub theme: Theme,
    pub hud: HudLayout,
    pub info: DaemonInfo,
    pub commands: Vec<CommandInfo>,
    pub settings: Vec<SettingInfo>,
    pub auth: AuthState,
    pub secrets: SecretsState,
}

/// How many chat entries a mirrored snapshot keeps.
pub const MAX_CHAT_ENTRIES: usize = 200;

impl StateSnapshot {
    /// Applies an event to a mirrored copy of the daemon's state. Every case is idempotent, because a
    /// client may receive an event that the snapshot it connected with already reflects. The match is
    /// exhaustive on purpose: a new event type must decide whether it changes mirrored state.
    pub fn apply(&mut self, event: &Event) {
        let session = &mut self.session;
        match event {
            Event::SessionOpened { state } => self.session = (**state).clone(),
            Event::SessionChanged { info } => {
                if session.info.id == info.id {
                    session.info = info.clone();
                }
            }

            Event::ChatMessage { message } => {
                if session.chat.iter().any(|c| c.message.id == message.id) {
                    return;
                }

                session.chat.push(ChatEntry {
                    message: message.clone(),
                    hidden: false,
                    highlighted: false,
                });
                if session.chat.len() > MAX_CHAT_ENTRIES {
                    let excess = session.chat.len() - MAX_CHAT_ENTRIES;
                    session.chat.drain(..excess);
                }
            }

            Event::MessageHidden { id, hidden } => {
                if let Some(c) = session.chat.iter_mut().find(|c| &c.message.id == id) {
                    c.hidden = *hidden;
                }
            }

            Event::MessageHighlighted { id, highlighted } => {
                if let Some(c) = session.chat.iter_mut().find(|c| &c.message.id == id) {
                    c.highlighted = *highlighted;
                }
            }

            Event::MessagePinned { id } => session.pinned = id.clone(),
            Event::WordFilterChanged { words } => self.word_filter = words.clone(),
            Event::TaskAdded { task } => {
                if !session.todo.tasks.iter().any(|t| t.id == task.id) {
                    session.todo.tasks.push(task.clone());
                }
            }

            Event::TaskDone { id } => {
                if let Some(t) = session.todo.tasks.iter_mut().find(|t| t.id == *id) {
                    t.done = true;
                }
            }

            Event::TaskRemoved { id } => {
                session.todo.tasks.retain(|t| t.id != *id);
                if session.todo.active == Some(*id) {
                    session.todo.active = None;
                }
            }

            Event::TaskActivated { id } => session.todo.active = *id,
            Event::TasksReordered { order } => {
                let rank = |id| order.iter().position(|o| *o == id);
                let mut keyed: Vec<_> = std::mem::take(&mut session.todo.tasks)
                    .into_iter()
                    .enumerate()
                    .map(|(i, t)| (rank(t.id).unwrap_or(order.len() + i), t))
                    .collect();
                keyed.sort_by_key(|(k, _)| *k);
                session.todo.tasks = keyed.into_iter().map(|(_, t)| t).collect();
            }

            Event::NoticeAdded { notice } => {
                if !session.notices.iter().any(|n| n.id == notice.id) {
                    session.notices.push(notice.clone());
                }
            }

            Event::NoticeRemoved { id } => session.notices.retain(|n| n.id != *id),
            Event::SummaryChanged { state } => session.summary = state.clone(),
            Event::PomodoroChanged { state } => self.pomodoro = *state,
            Event::MascotEnabledChanged { enabled } => self.mascot.enabled = *enabled,
            Event::MascotAiEnabledChanged { enabled } => self.mascot.ai_enabled = *enabled,
            Event::BrbModeChanged { enabled } => self.mascot.brb_mode = *enabled,
            Event::MascotModelChanged { model } => self.mascot.model = model.clone(),
            Event::MascotDirect { mood, prop, .. } => {
                if let Some(m) = mood {
                    self.mascot.mood = *m;
                }

                if let Some(p) = prop {
                    self.mascot.prop = *p;
                }
            }

            Event::MascotTelemetry { entry } => {
                if self.mascot.telemetry.iter().any(|t| t.id == entry.id) {
                    return;
                }

                self.mascot.telemetry.push(entry.clone());
                if self.mascot.telemetry.len() > crate::mascot::MAX_MASCOT_TELEMETRY {
                    let excess = self.mascot.telemetry.len() - crate::mascot::MAX_MASCOT_TELEMETRY;
                    self.mascot.telemetry.drain(..excess);
                }
            }

            Event::MascotTelemetryCleared => self.mascot.telemetry.clear(),
            Event::QuotaChanged { state } => self.quota = *state,
            Event::ObsChanged { state } => self.obs = state.clone(),
            Event::YoutubeChanged { state } => self.youtube = state.clone(),
            Event::VoiceChanged { state } => self.voice = state.clone(),
            Event::HealthChanged { state } => self.health = state.clone(),
            Event::ThemeChanged { theme } => self.theme = theme.clone(),
            Event::HudLayoutChanged { layout } => self.hud = layout.clone(),
            Event::CommandsChanged { commands } => self.commands = commands.clone(),
            Event::AuthChanged { auth } => self.auth = auth.clone(),
            Event::SecretsChanged { secrets } => self.secrets = *secrets,
            Event::SettingsChanged { settings, info } => {
                self.settings = settings.clone();
                self.info = info.clone();
            }

            Event::ScreenContextUpdated { snapshot } => {
                if session.info.id == snapshot.session_id
                    && !session.screen_snapshots.iter().any(|s| s.id == snapshot.id)
                {
                    session.screen_snapshots.push(snapshot.clone());
                }
            }

            // Momentary effects with no state to mirror.
            Event::TaskHighlighted { .. }
            | Event::TodoExpanded { .. }
            | Event::PomodoroPhaseChanged { .. }
            | Event::PomodoroHighlighted
            | Event::AnswerShown { .. }
            | Event::MascotPlay { .. }
            | Event::MascotCursor { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Author, Badges, ChatMessage, MessageKind, Platform};
    use crate::notice::{Notice, NoticeId, NoticeMode};
    use crate::todo::{Task, TaskId};

    fn msg(id: &str) -> ChatMessage {
        return ChatMessage {
            id: id.into(),
            platform: Platform::YouTube,
            author: Author {
                id: "a".into(),
                name: "n".into(),
                avatar_url: None,
                badges: Badges::default(),
            },
            text: "hi".into(),
            kind: MessageKind::Text,
            published_at_ms: 1,
        };
    }

    fn task(id: u64) -> Task {
        return Task {
            id: TaskId(id),
            title: format!("t{id}"),
            done: false,
        };
    }

    #[test]
    fn chat_is_deduped_capped_and_moderated() {
        let mut s = StateSnapshot::default();
        s.apply(&Event::ChatMessage { message: msg("a") });
        s.apply(&Event::ChatMessage { message: msg("a") });
        assert_eq!(s.session.chat.len(), 1);
        s.apply(&Event::MessageHidden {
            id: "a".into(),
            hidden: true,
        });
        s.apply(&Event::MessageHighlighted {
            id: "a".into(),
            highlighted: true,
        });
        s.apply(&Event::MessageHidden {
            id: "missing".into(),
            hidden: true,
        });
        assert!(s.session.chat[0].hidden && s.session.chat[0].highlighted);
        s.apply(&Event::MessagePinned {
            id: Some("a".into()),
        });
        assert_eq!(s.session.pinned.as_deref(), Some("a"));
        for i in 0..MAX_CHAT_ENTRIES + 5 {
            s.apply(&Event::ChatMessage {
                message: msg(&format!("m{i}")),
            });
        }

        assert_eq!(s.session.chat.len(), MAX_CHAT_ENTRIES);
        assert_eq!(
            s.session.chat.last().unwrap().message.id,
            format!("m{}", MAX_CHAT_ENTRIES + 4)
        );
    }

    #[test]
    fn tasks_follow_the_daemons_lifecycle_idempotently() {
        let mut s = StateSnapshot::default();
        for id in [1, 2, 3] {
            s.apply(&Event::TaskAdded { task: task(id) });
        }

        s.apply(&Event::TaskAdded { task: task(1) });
        assert_eq!(s.session.todo.tasks.len(), 3);
        s.apply(&Event::TaskActivated {
            id: Some(TaskId(1)),
        });
        s.apply(&Event::TaskDone { id: TaskId(1) });
        assert!(s.session.todo.tasks[0].done);
        s.apply(&Event::TaskRemoved { id: TaskId(1) });
        assert_eq!(
            s.session.todo.active, None,
            "removing the active task clears it"
        );
        s.apply(&Event::TasksReordered {
            order: vec![TaskId(3)],
        });
        assert_eq!(
            s.session
                .todo
                .tasks
                .iter()
                .map(|t| t.id.0)
                .collect::<Vec<_>>(),
            [3, 2],
            "unlisted tasks keep their order after the listed ones"
        );
    }

    #[test]
    fn notices_and_status_events_update_their_slice() {
        let mut s = StateSnapshot::default();
        let n = Notice {
            id: NoticeId(1),
            text: "x".into(),
            mode: NoticeMode::Static,
            expires_at_ms: None,
        };
        s.apply(&Event::NoticeAdded { notice: n.clone() });
        s.apply(&Event::NoticeAdded { notice: n });
        assert_eq!(s.session.notices.len(), 1);
        s.apply(&Event::NoticeRemoved { id: NoticeId(1) });
        assert!(s.session.notices.is_empty());

        s.apply(&Event::MascotEnabledChanged { enabled: false });
        assert!(!s.mascot.enabled);
        s.apply(&Event::MascotAiEnabledChanged { enabled: false });
        assert!(!s.mascot.ai_enabled);
        s.apply(&Event::BrbModeChanged { enabled: true });
        assert!(s.mascot.brb_mode);
        s.apply(&Event::MascotDirect {
            action: Some(crate::mascot::MascotAction::Drink),
            mood: Some(crate::mascot::MascotMood::Happy),
            prop: Some(crate::mascot::MascotProp::WaterBottle),
            speech: None,
        });

        assert_eq!(s.mascot.mood, crate::mascot::MascotMood::Happy);
        assert_eq!(s.mascot.prop, crate::mascot::MascotProp::WaterBottle);
        let q = QuotaState {
            used: 40,
            ..QuotaState::default()
        };
        s.apply(&Event::QuotaChanged { state: q });
        assert_eq!(s.quota.used, 40);
        let o = ObsState {
            status: crate::obs::ObsStatus::Connected,
            scene: Some("Main".into()),
        };
        s.apply(&Event::ObsChanged { state: o.clone() });
        assert_eq!(s.obs, o);
        let y = YoutubeState {
            status: crate::youtube::YoutubeStatus::Live,
            detail: None,
            bot_ready: true,
        };
        s.apply(&Event::YoutubeChanged { state: y.clone() });
        assert_eq!(s.youtube, y);
        let p = PomodoroState {
            round: 3,
            ..PomodoroState::default()
        };
        s.apply(&Event::PomodoroChanged { state: p });
        assert_eq!(s.pomodoro.round, 3);
    }

    #[test]
    fn a_new_session_replaces_everything_session_scoped_and_nothing_else() {
        use crate::session::{SessionId, SessionInfo, SessionState, SessionStatus};
        let mut s = StateSnapshot::default();
        s.apply(&Event::ChatMessage { message: msg("a") });
        s.apply(&Event::TaskAdded { task: task(1) });
        s.apply(&Event::WordFilterChanged {
            words: vec!["x".into()],
        });
        let next = SessionInfo {
            id: SessionId(2),
            ..SessionInfo::default()
        };
        s.apply(&Event::SessionOpened {
            state: Box::new(SessionState {
                info: next.clone(),
                ..SessionState::default()
            }),
        });
        assert!(s.session.chat.is_empty() && s.session.todo.tasks.is_empty());
        assert_eq!(s.word_filter, ["x"], "shared state stays");

        let stale = SessionInfo {
            id: SessionId(1),
            status: SessionStatus::Ended,
            ..SessionInfo::default()
        };
        s.apply(&Event::SessionChanged { info: stale });
        assert_eq!(
            s.session.info, next,
            "a change to another session is ignored"
        );
        let live = SessionInfo {
            status: SessionStatus::Live,
            ..next
        };
        s.apply(&Event::SessionChanged { info: live.clone() });
        assert_eq!(s.session.info, live);
    }

    #[test]
    fn momentary_events_change_nothing() {
        let mut s = StateSnapshot::default();
        let before = s.clone();
        s.apply(&Event::TodoExpanded { seconds: 10 });
        s.apply(&Event::PomodoroHighlighted);
        s.apply(&Event::MascotPlay {
            action: crate::mascot::MascotAction::Jump,
        });
        assert_eq!(s, before);
    }
}
