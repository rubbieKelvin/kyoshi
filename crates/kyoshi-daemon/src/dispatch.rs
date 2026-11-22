use crate::runtime::Runtime;
use crate::storage::StorageError;
use crate::command_store::Edit;
use crate::signin;
use crate::{notices, todo};
use kyoshi_core::{Author, Badges, ChatMessage, Command, CommandError, Event, MessageKind, ModerationAction, Platform, Role};
use std::sync::atomic::{AtomicU64, Ordering};

impl From<StorageError> for CommandError {
    fn from(e: StorageError) -> Self {
        tracing::error!("storage: {e}");
        return CommandError::Invalid { reason: "internal error".into() };
    }
}

/// Deletes the current stream's voice log and what was made from it, here and in the caches.
async fn wipe_voice_log(rt: &Runtime) -> Result<(), CommandError> {
    let stream = rt.live_chat.get().unwrap_or_else(|| crate::voice::UNKNOWN_STREAM.to_string());
    let mut gone = rt.storage.wipe_transcript(Some(&stream)).await?;
    if stream != crate::voice::UNKNOWN_STREAM {
        gone += rt.storage.wipe_transcript(Some(crate::voice::UNKNOWN_STREAM)).await?;
    }
    rt.answers.clear();
    rt.digest.reset();
    tracing::info!(segments = gone, "voice log wiped");
    return Ok(());
}

/// Executes a client command: persists the change, then publishes the resulting event.
pub async fn execute(rt: &Runtime, command: Command) -> Result<(), CommandError> {
    match command {
        Command::Moderate { message_id, action } => return moderate(rt, message_id, action).await,
        Command::SetWordFilter { words } => {
            let words = clean_words(words);
            rt.storage.set_word_filter(&words).await?;
            rt.bus.publish(Event::WordFilterChanged { words });
            return Ok(());
        }
        Command::SimulateChat { name, role, text, kind } => return simulate_chat(rt, name, role, text, kind).await,
        Command::AddNotice { text, mode, duration_secs } => {
            let events = notices::add(&rt.storage, &rt.cfg().notices, &text, mode, duration_secs, notices::now_ms()).await?;
            return publish(rt, events);
        }
        Command::RemoveNotice { id } => return publish(rt, notices::remove(&rt.storage, id).await?),
        Command::ClearNotices => return publish(rt, notices::clear(&rt.storage).await?),
        Command::Pomodoro { action } => return publish(rt, rt.pomodoro.apply(action, notices::now_ms())),
        Command::PlayMascot { action } => {
            return publish(rt, rt.mascot.submit(action, crate::mascot::Source::Test, std::time::Instant::now()));
        }
        Command::SetMascotEnabled { enabled } => return publish(rt, rt.mascot.set_enabled(&rt.storage, enabled).await?),
        Command::Obs { action } => return rt.obs.run(&action).await,
        Command::DeleteMessage { message_id } => {
            if !rt.storage.message_exists(&message_id).await? {
                return Err(CommandError::NotFound);
            }
            return rt.bot.delete(&message_id).map_err(|reason| CommandError::Invalid { reason: reason.into() });
        }
        Command::UpdateCommand { name, patch } => {
            return publish_commands(rt, rt.commands.edit(Edit::Update { name, patch }));
        }
        Command::AddCustomCommand { spec } => return publish_commands(rt, rt.commands.edit(Edit::Add(spec))),
        Command::DeleteCustomCommand { name } => return publish_commands(rt, rt.commands.edit(Edit::Delete(name))),
        Command::SetSetting { key, value } => return rt.settings.set(&key, value),
        Command::ResetSetting { key } => return rt.settings.reset(&key),
        Command::SetSecret { kind, value } => return signin::set_secret(rt, kind, value),
        Command::ClearSecret { kind } => return signin::clear_secret(rt, kind),
        Command::SignIn { account } => return signin::sign_in(rt, account),
        Command::SignOut { account } => return signin::sign_out(rt, account).await,
        Command::ConnectYoutube => {
            // Going live: check everything first, so a problem shows before the stream does.
            rt.health.request();
            rt.request_connect();
            return Ok(());
        }
        Command::DisconnectYoutube => {
            rt.disconnect_youtube();
            return Ok(());
        }
        Command::SetVoicePaused { paused } => {
            rt.voice.set_paused(paused);
            return Ok(());
        }
        Command::CheckHealth => {
            rt.health.request();
            return Ok(());
        }
        Command::RequestMicrophone => {
            crate::health::request_microphone(rt);
            return Ok(());
        }
        Command::PrepareSpeech => {
            crate::health::prepare_speech(rt);
            return Ok(());
        }
        Command::ToggleVoicePaused => {
            rt.voice.toggle_paused();
            return Ok(());
        }
        Command::WipeVoiceLog => return wipe_voice_log(rt).await,
        Command::StopDaemon => {
            rt.request_stop();
            return Ok(());
        }
        Command::RestartDaemon => {
            rt.request_restart();
            return Ok(());
        }
        Command::GetSnapshot => return Ok(()),
        Command::AddTask { title } => return publish(rt, todo::add(&rt.storage, &title).await?),
        Command::CompleteActiveTask => return publish(rt, todo::complete_active(&rt.storage).await?),
        Command::CompleteTask { id } => return publish(rt, todo::complete(&rt.storage, id).await?),
        Command::RemoveTask { id } => return publish(rt, todo::remove(&rt.storage, id).await?),
        Command::SetActiveTask { id } => return publish(rt, todo::set_active(&rt.storage, id).await?),
        Command::ReorderTasks { order } => return publish(rt, todo::reorder(&rt.storage, &order).await?),
    }
}

static SIM_COUNTER: AtomicU64 = AtomicU64::new(0);
const MAX_SIM_TEXT_CHARS: usize = 500;

async fn simulate_chat(rt: &Runtime, name: String, role: Role, text: String, kind: MessageKind) -> Result<(), CommandError> {
    let (name, text) = (name.trim(), text.trim());
    if name.is_empty() || (text.is_empty() && kind == MessageKind::Text) {
        return Err(CommandError::Invalid { reason: "name and text must not be empty".into() });
    }
    let now_ms = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)) as i64;
    let badges = Badges {
        owner: role == Role::Owner,
        moderator: role == Role::Moderator,
        member: role == Role::Member,
        verified: false,
    };
    let message = ChatMessage {
        id: format!("sim-{now_ms}-{}", SIM_COUNTER.fetch_add(1, Ordering::Relaxed)),
        platform: Platform::YouTube,
        author: Author { id: format!("sim:{}", name.to_lowercase()), name: name.into(), avatar_url: None, badges },
        text: text.chars().take(MAX_SIM_TEXT_CHARS).collect(),
        kind,
        published_at_ms: now_ms,
    };
    crate::ingest::accept(rt, message).await;
    return Ok(());
}

fn publish_commands(rt: &Runtime, result: Result<Vec<kyoshi_core::CommandInfo>, CommandError>) -> Result<(), CommandError> {
    rt.bus.publish(Event::CommandsChanged { commands: result? });
    return Ok(());
}

fn publish(rt: &Runtime, events: Vec<Event>) -> Result<(), CommandError> {
    for e in events {
        rt.bus.publish(e);
    }
    return Ok(());
}

async fn moderate(rt: &Runtime, id: String, action: ModerationAction) -> Result<(), CommandError> {
    let found = match action {
        ModerationAction::Hide | ModerationAction::Unhide => {
            rt.storage.set_hidden(&id, action == ModerationAction::Hide).await?
        }
        ModerationAction::Highlight | ModerationAction::Unhighlight => {
            rt.storage.set_highlighted(&id, action == ModerationAction::Highlight).await?
        }
        ModerationAction::Pin => {
            let exists = rt.storage.message_exists(&id).await?;
            if exists {
                rt.storage.set_pinned(Some(&id)).await?;
            }
            exists
        }
        ModerationAction::Unpin => {
            if rt.storage.pinned().await?.as_deref() == Some(id.as_str()) {
                rt.storage.set_pinned(None).await?;
            }
            true
        }
    };
    if !found {
        return Err(CommandError::NotFound);
    }
    let event = match action {
        ModerationAction::Hide => Event::MessageHidden { id, hidden: true },
        ModerationAction::Unhide => Event::MessageHidden { id, hidden: false },
        ModerationAction::Highlight => Event::MessageHighlighted { id, highlighted: true },
        ModerationAction::Unhighlight => Event::MessageHighlighted { id, highlighted: false },
        ModerationAction::Pin => Event::MessagePinned { id: Some(id) },
        ModerationAction::Unpin => Event::MessagePinned { id: None },
    };
    rt.bus.publish(event);
    return Ok(());
}

/// Trims, drops blanks and removes case-insensitive duplicates, keeping first spelling.
fn clean_words(words: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    return words
        .into_iter()
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty() && seen.insert(w.to_lowercase()))
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::Storage;
    use kyoshi_core::NoticeMode;
    use kyoshi_core::{Author, Badges, ChatMessage, MessageKind, Platform, TaskId};

    async fn rt_with_message() -> Runtime {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let m = ChatMessage {
            id: "m1".into(),
            platform: Platform::YouTube,
            author: Author { id: "a".into(), name: "n".into(), avatar_url: None, badges: Badges::default() },
            text: "hi".into(),
            kind: MessageKind::Text,
            published_at_ms: 1,
        };
        rt.storage.insert_message(&m).await.unwrap();
        return rt;
    }

    fn moderate_cmd(action: ModerationAction, id: &str) -> Command {
        return Command::Moderate { message_id: id.into(), action };
    }

    #[tokio::test]
    async fn hide_and_highlight_persist_and_publish() {
        let rt = rt_with_message().await;
        let mut sub = rt.bus.subscribe();
        execute(&rt, moderate_cmd(ModerationAction::Hide, "m1")).await.unwrap();
        execute(&rt, moderate_cmd(ModerationAction::Highlight, "m1")).await.unwrap();
        assert_eq!(sub.try_recv().unwrap(), Event::MessageHidden { id: "m1".into(), hidden: true });
        assert_eq!(sub.try_recv().unwrap(), Event::MessageHighlighted { id: "m1".into(), highlighted: true });
        let chat = rt.storage.recent_chat(10).await.unwrap();
        assert!(chat[0].hidden && chat[0].highlighted);
        execute(&rt, moderate_cmd(ModerationAction::Unhide, "m1")).await.unwrap();
        assert!(!rt.storage.recent_chat(10).await.unwrap()[0].hidden);
    }

    #[tokio::test]
    async fn pin_replaces_and_unpin_only_clears_matching() {
        let rt = rt_with_message().await;
        execute(&rt, moderate_cmd(ModerationAction::Pin, "m1")).await.unwrap();
        assert_eq!(rt.storage.pinned().await.unwrap().as_deref(), Some("m1"));
        execute(&rt, moderate_cmd(ModerationAction::Unpin, "other")).await.unwrap();
        assert_eq!(rt.storage.pinned().await.unwrap().as_deref(), Some("m1"));
        execute(&rt, moderate_cmd(ModerationAction::Unpin, "m1")).await.unwrap();
        assert_eq!(rt.storage.pinned().await.unwrap(), None);
    }

    #[tokio::test]
    async fn unknown_message_is_not_found_and_publishes_nothing() {
        let rt = rt_with_message().await;
        let mut sub = rt.bus.subscribe();
        for action in [ModerationAction::Hide, ModerationAction::Highlight, ModerationAction::Pin] {
            assert_eq!(execute(&rt, moderate_cmd(action, "nope")).await, Err(CommandError::NotFound));
        }
        assert!(sub.try_recv().is_err());
        assert_eq!(rt.storage.pinned().await.unwrap(), None);
    }

    #[tokio::test]
    async fn word_filter_is_cleaned_stored_and_published() {
        let rt = rt_with_message().await;
        let mut sub = rt.bus.subscribe();
        let words = vec![" Spam ".into(), "spam".into(), "".into(), "scam".into()];
        execute(&rt, Command::SetWordFilter { words }).await.unwrap();
        let expected = vec!["Spam".to_string(), "scam".to_string()];
        assert_eq!(rt.storage.word_filter().await.unwrap(), expected);
        assert_eq!(sub.try_recv().unwrap(), Event::WordFilterChanged { words: expected });
    }

    #[tokio::test]
    async fn simulated_chat_is_stored_and_published_with_role_badges() {
        let rt = rt_with_message().await;
        let mut sub = rt.bus.subscribe();
        execute(&rt, Command::SimulateChat { name: "Boss".into(), role: Role::Owner, text: " !todo add x ".into(), kind: MessageKind::Text })
            .await
            .unwrap();
        let Event::ChatMessage { message } = sub.try_recv().unwrap() else { panic!() };
        assert_eq!(message.text, "!todo add x");
        assert_eq!(message.author.badges.role(), Role::Owner);
        assert!(message.is_command());
        assert!(rt.storage.message_exists(&message.id).await.unwrap());
        let sc = MessageKind::SuperChat { amount_micros: 5_000_000, currency: "USD".into(), amount_display: "$5.00".into(), tier: 3 };
        execute(&rt, Command::SimulateChat { name: "Rich".into(), role: Role::Everyone, text: String::new(), kind: sc.clone() }).await.unwrap();
        let Event::ChatMessage { message } = sub.try_recv().unwrap() else { panic!() };
        assert_eq!(message.kind, sc);
        let bad = Command::SimulateChat { name: " ".into(), role: Role::Everyone, text: "hi".into(), kind: MessageKind::Text };
        assert!(matches!(execute(&rt, bad).await, Err(CommandError::Invalid { .. })));
    }

    #[tokio::test]
    async fn notice_commands_publish_events() {
        let rt = rt_with_message().await;
        let mut sub = rt.bus.subscribe();
        let add = Command::AddNotice { text: "back in 5".into(), mode: NoticeMode::Static, duration_secs: Some(300) };
        execute(&rt, add).await.unwrap();
        let Event::NoticeAdded { notice } = sub.try_recv().unwrap() else { panic!() };
        assert!(notice.expires_at_ms.is_some());
        execute(&rt, Command::RemoveNotice { id: notice.id }).await.unwrap();
        assert_eq!(sub.try_recv().unwrap(), Event::NoticeRemoved { id: notice.id });
        assert_eq!(execute(&rt, Command::RemoveNotice { id: notice.id }).await, Err(CommandError::NotFound));
        execute(&rt, Command::ClearNotices).await.unwrap();
    }

    #[tokio::test]
    async fn delete_message_needs_a_known_message_and_a_signed_in_bot() {
        let rt = rt_with_message().await;
        let unknown = Command::DeleteMessage { message_id: "nope".into() };
        assert_eq!(execute(&rt, unknown).await, Err(CommandError::NotFound));
        let known = Command::DeleteMessage { message_id: "m1".into() };
        assert_eq!(
            execute(&rt, known).await,
            Err(CommandError::Invalid { reason: "the bot account is not signed in".into() })
        );
    }

    #[tokio::test]
    async fn command_edits_need_a_config_file_and_publish_the_new_list() {
        use kyoshi_core::{CommandPatch, CustomCommandSpec};
        let rt = rt_with_message().await;
        let add = CustomCommandSpec {
            name: "brb".into(),
            aliases: vec![],
            permission: Role::Everyone,
            user_cooldown_secs: 0,
            global_cooldown_secs: 0,
            actions: vec![],
        };
        assert!(matches!(execute(&rt, Command::AddCustomCommand { spec: add.clone() }).await, Err(CommandError::Invalid { .. })));

        let dir = tempfile::tempdir().unwrap();
        rt.commands.attach_file(dir.path().join("config.toml"));
        let mut sub = rt.bus.subscribe();
        execute(&rt, Command::AddCustomCommand { spec: add }).await.unwrap();
        let Event::CommandsChanged { commands } = sub.try_recv().unwrap() else { panic!() };
        assert!(commands.iter().any(|c| c.name == "brb" && !c.builtin));
        let off = CommandPatch { enabled: Some(false), ..Default::default() };
        execute(&rt, Command::UpdateCommand { name: "help".into(), patch: off }).await.unwrap();
        assert_eq!(execute(&rt, Command::DeleteCustomCommand { name: "nope".into() }).await, Err(CommandError::NotFound));
        assert!(rt.snapshot().await.unwrap().commands.iter().any(|c| c.name == "help" && !c.enabled));
    }

    #[tokio::test]
    async fn complete_active_task_ticks_the_active_one_and_promotes_the_next() {
        let rt = rt_with_message().await;
        assert_eq!(execute(&rt, Command::CompleteActiveTask).await, Err(CommandError::NotFound), "no tasks yet");
        execute(&rt, Command::AddTask { title: "a".into() }).await.unwrap();
        execute(&rt, Command::AddTask { title: "b".into() }).await.unwrap();
        let mut sub = rt.bus.subscribe();
        execute(&rt, Command::CompleteActiveTask).await.unwrap();
        assert!(matches!(sub.try_recv().unwrap(), Event::TaskDone { .. }));
        assert!(matches!(sub.try_recv().unwrap(), Event::TaskActivated { id: Some(_) }));
        let todo = rt.storage.todo().await.unwrap();
        assert!(todo.tasks[0].done && todo.active == Some(todo.tasks[1].id));
    }

    #[tokio::test]
    async fn the_voice_log_can_be_toggled_and_wiped() {
        let rt = rt_with_message().await;
        assert!(!rt.voice.paused());
        execute(&rt, Command::ToggleVoicePaused).await.unwrap();
        assert!(rt.voice.paused());
        execute(&rt, Command::ToggleVoicePaused).await.unwrap();
        assert!(!rt.voice.paused());

        rt.live_chat.set("now".into());
        rt.storage.add_segment("now", 1, 0.0, 1.0, "private thought").await.unwrap();
        rt.storage.add_segment("unknown", 1, 0.0, 1.0, "before the chat id").await.unwrap();
        rt.storage.add_segment("earlier", 1, 0.0, 1.0, "an older stream").await.unwrap();
        execute(&rt, Command::WipeVoiceLog).await.unwrap();
        assert!(rt.storage.search_transcript("private", None, 5).await.unwrap().is_empty());
        assert!(rt.storage.search_transcript("chat id", None, 5).await.unwrap().is_empty());
        assert_eq!(rt.storage.search_transcript("older", None, 5).await.unwrap().len(), 1, "other streams are kept");
        assert_eq!(rt.digest.state(), kyoshi_core::SummaryState::default());
    }

    #[tokio::test]
    async fn pomodoro_command_updates_the_timer_and_publishes() {
        let rt = rt_with_message().await;
        let mut sub = rt.bus.subscribe();
        execute(&rt, Command::Pomodoro { action: kyoshi_core::PomodoroAction::Start }).await.unwrap();
        let Event::PomodoroChanged { state } = sub.try_recv().unwrap() else { panic!() };
        assert_eq!(state.status, kyoshi_core::PomodoroStatus::Running);
        assert_eq!(rt.snapshot().await.unwrap().pomodoro, state);
    }

    #[tokio::test]
    async fn task_commands_go_through_the_todo_service() {
        let rt = rt_with_message().await;
        let mut sub = rt.bus.subscribe();
        execute(&rt, Command::AddTask { title: "write docs".into() }).await.unwrap();
        assert!(matches!(sub.try_recv().unwrap(), Event::TaskAdded { .. }));
        assert!(matches!(sub.try_recv().unwrap(), Event::TaskActivated { id: Some(_) }));
        assert_eq!(execute(&rt, Command::CompleteTask { id: TaskId(999) }).await, Err(CommandError::NotFound));
    }
}
