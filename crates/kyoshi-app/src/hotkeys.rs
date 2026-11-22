//! Global hotkeys, which work while another app is in front. The bindings come from the daemon's
//! config (via the snapshot); pressing one sends a command to the daemon.

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use kyoshi_core::{Command, HotkeyBindings, PomodoroAction};
use std::collections::HashMap;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    TickTask,
    StartPomodoro,
    ToggleVoice,
}

impl HotkeyAction {
    pub fn label(self) -> &'static str {
        return match self {
            HotkeyAction::TickTask => "Tick off the active task",
            HotkeyAction::StartPomodoro => "Start the Pomodoro timer",
            HotkeyAction::ToggleVoice => "Pause or resume the voice log",
        };
    }

    pub fn command(self) -> Command {
        return match self {
            HotkeyAction::TickTask => Command::CompleteActiveTask,
            HotkeyAction::StartPomodoro => Command::Pomodoro { action: PomodoroAction::Start },
            HotkeyAction::ToggleVoice => Command::ToggleVoicePaused,
        };
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Registration {
    Unbound,
    Active,
    /// The binding is invalid, or macOS or another app already holds it.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyStatus {
    pub action: HotkeyAction,
    pub binding: String,
    pub registration: Registration,
}

/// Parses a binding such as `ctrl+alt+cmd+d`; an empty one means unbound.
pub fn parse_binding(text: &str) -> Result<Option<HotKey>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    return HotKey::from_str(t).map(Some).map_err(|e| format!("`{t}` isn't a valid shortcut ({e})"));
}

/// A binding the way macOS menus show it: `ctrl+alt+cmd+d` becomes ⌃⌥⌘D.
pub fn pretty_binding(text: &str) -> String {
    let mut out = String::new();
    for token in text.split('+').map(str::trim).filter(|t| !t.is_empty()) {
        let symbol = match token.to_lowercase().as_str() {
            "ctrl" | "control" => "⌃".to_string(),
            "alt" | "option" => "⌥".to_string(),
            "shift" => "⇧".to_string(),
            "cmd" | "command" | "super" | "meta" => "⌘".to_string(),
            other => other.strip_prefix("key").map(|k| k.to_uppercase()).unwrap_or_else(|| token.to_uppercase()),
        };
        out.push_str(&symbol);
    }
    return out;
}

fn bindings(b: &HotkeyBindings) -> [(HotkeyAction, &str); 3] {
    return [
        (HotkeyAction::TickTask, b.tick_task.as_str()),
        (HotkeyAction::StartPomodoro, b.start_pomodoro.as_str()),
        (HotkeyAction::ToggleVoice, b.toggle_voice.as_str()),
    ];
}

/// The registered hotkeys. Must be created, and used, on the main thread.
pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    registered: Vec<HotKey>,
    actions: HashMap<u32, HotkeyAction>,
    applied: Option<HotkeyBindings>,
    status: Vec<HotkeyStatus>,
}

impl Hotkeys {
    pub fn new() -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new().map_err(|e| format!("global hotkeys are unavailable: {e}"))?;
        return Ok(Self { manager, registered: Vec::new(), actions: HashMap::new(), applied: None, status: Vec::new() });
    }

    pub fn status(&self) -> &[HotkeyStatus] {
        return &self.status;
    }

    pub fn action_for(&self, id: u32) -> Option<HotkeyAction> {
        return self.actions.get(&id).copied();
    }

    /// Registers the bindings, replacing any earlier ones. Does nothing if they haven't changed.
    pub fn apply(&mut self, wanted: &HotkeyBindings) {
        if self.applied.as_ref() == Some(wanted) {
            return;
        }
        for hotkey in self.registered.drain(..) {
            let _ = self.manager.unregister(hotkey);
        }
        self.actions.clear();
        self.status.clear();
        for (action, text) in bindings(wanted) {
            let registration = match parse_binding(text) {
                Ok(None) => Registration::Unbound,
                Ok(Some(hotkey)) => match self.manager.register(hotkey) {
                    Ok(()) => {
                        self.registered.push(hotkey);
                        self.actions.insert(hotkey.id(), action);
                        Registration::Active
                    }
                    Err(global_hotkey::Error::AlreadyRegistered(_)) => {
                        Registration::Failed("another app, or another copy of Kyoshi, already uses this shortcut".into())
                    }
                    Err(e) => Registration::Failed(e.to_string()),
                },
                Err(e) => Registration::Failed(e),
            };
            self.status.push(HotkeyStatus { action, binding: text.to_string(), registration });
        }
        self.applied = Some(wanted.clone());
    }
}

/// Forwards hotkey presses (not releases) from the global channel, on a thread of its own.
pub fn listen() -> async_channel::Receiver<u32> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::Builder::new()
        .name("kyoshi-hotkeys".into())
        .spawn(move || {
            let events = GlobalHotKeyEvent::receiver();
            while let Ok(event) = events.recv() {
                if event.state == HotKeyState::Pressed && tx.send_blocking(event.id).is_err() {
                    return;
                }
            }
        })
        .expect("spawning the hotkey listener");
    return rx;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_parse_and_blank_means_unbound() {
        assert_eq!(parse_binding("").unwrap(), None);
        assert_eq!(parse_binding("   ").unwrap(), None);
        let a = parse_binding("ctrl+alt+cmd+d").unwrap().unwrap();
        let b = parse_binding("Control + Option + Command + KeyD").unwrap().unwrap();
        assert_eq!(a.id(), b.id(), "the same shortcut however it's spelled");
        assert_ne!(a.id(), parse_binding("ctrl+alt+cmd+p").unwrap().unwrap().id());
        assert!(parse_binding("ctrl+alt+").is_err());
        assert!(parse_binding("ctrl+alt+cmd+banana").is_err());
        assert!(parse_binding("d+ctrl").is_err(), "modifiers come first");
    }

    #[test]
    fn bindings_display_like_macos_menus() {
        assert_eq!(pretty_binding("ctrl+alt+cmd+d"), "⌃⌥⌘D");
        assert_eq!(pretty_binding("Shift + Command + KeyT"), "⇧⌘T");
        assert_eq!(pretty_binding("cmd+1"), "⌘1");
        assert_eq!(pretty_binding(""), "");
    }

    #[test]
    fn actions_map_to_daemon_commands() {
        assert_eq!(HotkeyAction::TickTask.command(), Command::CompleteActiveTask);
        assert_eq!(HotkeyAction::StartPomodoro.command(), Command::Pomodoro { action: PomodoroAction::Start });
    }
}
