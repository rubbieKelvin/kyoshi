//! The menu-bar icon: quick actions without bringing the window forward. It keeps the app running
//! when the window is closed.

use kyoshi_core::{Command, PomodoroAction, PomodoroStatus, StateSnapshot, VoiceStatus};
use std::collections::HashMap;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    TickTask,
    TogglePomodoro,
    ToggleVoice,
    Quit,
}

const MAX_TITLE_CHARS: usize = 26;

/// What the changing menu items say and whether they can be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    pub task: String,
    pub task_enabled: bool,
    pub pomodoro: String,
    pub voice: String,
    /// Whether the microphone is being transcribed; the menu bar then shows a recording dot.
    pub recording: bool,
}

fn clip(title: &str) -> String {
    if title.chars().count() <= MAX_TITLE_CHARS {
        return title.to_string();
    }
    let cut: String = title.chars().take(MAX_TITLE_CHARS - 1).collect();
    return format!("{cut}…");
}

pub fn labels(s: &StateSnapshot) -> Labels {
    let todo = &s.session.todo;
    let active = todo.active.and_then(|id| todo.tasks.iter().find(|t| t.id == id && !t.done));
    let (task, task_enabled) = match active {
        Some(t) => (format!("Done: {}", clip(&t.title)), true),
        None => ("Tick off the active task".to_string(), false),
    };
    let pomodoro = match s.pomodoro.status {
        PomodoroStatus::Running => "Pause Pomodoro",
        PomodoroStatus::Paused => "Resume Pomodoro",
        PomodoroStatus::Idle => "Start Pomodoro",
    };
    let (voice, recording) = match s.voice.status {
        VoiceStatus::Paused => ("Resume voice log", false),
        VoiceStatus::Listening => ("Pause voice log (recording)", true),
        _ => ("Pause voice log", false),
    };
    return Labels { task, task_enabled, pomodoro: pomodoro.to_string(), voice: voice.to_string(), recording };
}

/// The command a menu item sends, if it sends one; `Show` and `Quit` are handled by the app itself.
pub fn command_for(action: TrayAction, s: &StateSnapshot) -> Option<Command> {
    return match action {
        TrayAction::TickTask => labels(s).task_enabled.then_some(Command::CompleteActiveTask),
        TrayAction::TogglePomodoro => {
            let a = if s.pomodoro.status == PomodoroStatus::Running { PomodoroAction::Pause } else { PomodoroAction::Start };
            Some(Command::Pomodoro { action: a })
        }
        TrayAction::ToggleVoice => Some(Command::ToggleVoicePaused),
        TrayAction::Show | TrayAction::Quit => None,
    };
}

fn segment_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / (abx * abx + aby * aby)).clamp(0.0, 1.0);
    return ((p.0 - (a.0 + t * abx)).powi(2) + (p.1 - (a.1 + t * aby)).powi(2)).sqrt();
}

/// A black disc with a "K" cut out of it. Only the alpha matters: macOS tints a template icon to suit
/// the menu bar. Drawn on a square canvas of `size` pixels.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let (c, r) = (s / 2.0, s * 0.46);
    let half = s * 0.065;
    let stem = ((s * 0.36, s * 0.26), (s * 0.36, s * 0.74));
    let upper = ((s * 0.38, s * 0.50), (s * 0.66, s * 0.26));
    let lower = ((s * 0.38, s * 0.50), (s * 0.66, s * 0.74));
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let disc = (r + 0.5 - ((p.0 - c).powi(2) + (p.1 - c).powi(2)).sqrt()).clamp(0.0, 1.0);
            let d = segment_distance(p, stem.0, stem.1).min(segment_distance(p, upper.0, upper.1)).min(segment_distance(p, lower.0, lower.1));
            let k = (half + 0.5 - d).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (disc * (1.0 - k) * 255.0).round() as u8]);
        }
    }
    return out;
}

pub struct Tray {
    icon: TrayIcon,
    task: MenuItem,
    pomodoro: MenuItem,
    voice: MenuItem,
    actions: HashMap<MenuId, TrayAction>,
    shown: Option<Labels>,
}

impl Tray {
    /// Must be created on the main thread, once the app is running.
    pub fn new() -> Result<Self, String> {
        let show = MenuItem::new("Show Kyoshi", true, None);
        let task = MenuItem::new("Tick off the active task", false, None);
        let pomodoro = MenuItem::new("Start Pomodoro", true, None);
        let voice = MenuItem::new("Pause voice log", true, None);
        let quit = MenuItem::new("Quit Kyoshi", true, None);
        let menu = Menu::new();
        let sep = || PredefinedMenuItem::separator();
        menu.append_items(&[&show, &sep(), &task, &pomodoro, &voice, &sep(), &quit]).map_err(|e| format!("building the menu: {e}"))?;

        const SIZE: u32 = 44;
        let icon = Icon::from_rgba(icon_rgba(SIZE), SIZE, SIZE).map_err(|e| format!("building the icon: {e}"))?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon_templated(icon)
            .with_tooltip("Kyoshi")
            .build()
            .map_err(|e| format!("creating the menu-bar icon: {e}"))?;

        let actions = HashMap::from([
            (show.id().clone(), TrayAction::Show),
            (task.id().clone(), TrayAction::TickTask),
            (pomodoro.id().clone(), TrayAction::TogglePomodoro),
            (voice.id().clone(), TrayAction::ToggleVoice),
            (quit.id().clone(), TrayAction::Quit),
        ]);
        return Ok(Self { icon: tray, task, pomodoro, voice, actions, shown: None });
    }

    pub fn action_for(&self, id: &MenuId) -> Option<TrayAction> {
        return self.actions.get(id).copied();
    }

    /// Brings the changing items in line with the state; does nothing if they already match.
    pub fn sync(&mut self, s: &StateSnapshot) {
        let wanted = labels(s);
        if self.shown.as_ref() == Some(&wanted) {
            return;
        }
        self.task.set_text(&wanted.task);
        self.task.set_enabled(wanted.task_enabled);
        self.pomodoro.set_text(&wanted.pomodoro);
        self.voice.set_text(&wanted.voice);
        self.icon.set_title(wanted.recording.then_some("● REC"));
        self.shown = Some(wanted);
    }
}

/// Forwards menu clicks from the global channel, on a thread of its own.
pub fn listen() -> async_channel::Receiver<MenuId> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::Builder::new()
        .name("kyoshi-tray".into())
        .spawn(move || {
            let events = MenuEvent::receiver();
            while let Ok(event) = events.recv() {
                if tx.send_blocking(event.id).is_err() {
                    return;
                }
            }
        })
        .expect("spawning the menu listener");
    return rx;
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyoshi_core::{PomodoroState, Task, TaskId};

    fn snapshot(active_title: Option<&str>, status: PomodoroStatus) -> StateSnapshot {
        let mut s = StateSnapshot::default();
        if let Some(t) = active_title {
            s.session.todo.tasks.push(Task { id: TaskId(1), title: t.into(), done: false });
            s.session.todo.active = Some(TaskId(1));
        }
        s.pomodoro = PomodoroState { status, ..PomodoroState::default() };
        return s;
    }

    #[test]
    fn the_task_item_names_the_active_task_and_is_off_without_one() {
        let l = labels(&snapshot(Some("Write the docs"), PomodoroStatus::Idle));
        assert_eq!((l.task.as_str(), l.task_enabled), ("Done: Write the docs", true));
        let l = labels(&snapshot(None, PomodoroStatus::Idle));
        assert_eq!((l.task.as_str(), l.task_enabled), ("Tick off the active task", false));
        let long = labels(&snapshot(Some("A very long task title that would stretch the menu"), PomodoroStatus::Idle));
        assert!(long.task.chars().count() <= "Done: ".len() + MAX_TITLE_CHARS && long.task.ends_with('…'), "{}", long.task);

        let mut done = snapshot(Some("x"), PomodoroStatus::Idle);
        done.session.todo.tasks[0].done = true;
        assert!(!labels(&done).task_enabled, "a finished task can't be ticked again");
    }

    #[test]
    fn the_pomodoro_item_follows_the_timer() {
        let text = |st| labels(&snapshot(None, st)).pomodoro;
        assert_eq!(text(PomodoroStatus::Idle), "Start Pomodoro");
        assert_eq!(text(PomodoroStatus::Running), "Pause Pomodoro");
        assert_eq!(text(PomodoroStatus::Paused), "Resume Pomodoro");
    }

    #[test]
    fn the_menu_bar_shows_when_the_microphone_is_recording() {
        let mut s = snapshot(None, PomodoroStatus::Idle);
        assert_eq!((labels(&s).voice.as_str(), labels(&s).recording), ("Pause voice log", false));
        s.voice.status = VoiceStatus::Listening;
        assert!(labels(&s).recording);
        s.voice.status = VoiceStatus::Paused;
        assert_eq!((labels(&s).voice.as_str(), labels(&s).recording), ("Resume voice log", false));
        assert_eq!(command_for(TrayAction::ToggleVoice, &s), Some(Command::ToggleVoicePaused));
    }

    #[test]
    fn menu_items_send_the_right_commands() {
        let with_task = snapshot(Some("a"), PomodoroStatus::Idle);
        assert_eq!(command_for(TrayAction::TickTask, &with_task), Some(Command::CompleteActiveTask));
        assert_eq!(command_for(TrayAction::TickTask, &snapshot(None, PomodoroStatus::Idle)), None, "nothing to tick");
        let start = Some(Command::Pomodoro { action: PomodoroAction::Start });
        assert_eq!(command_for(TrayAction::TogglePomodoro, &snapshot(None, PomodoroStatus::Idle)), start);
        assert_eq!(command_for(TrayAction::TogglePomodoro, &snapshot(None, PomodoroStatus::Paused)), start);
        let pause = Some(Command::Pomodoro { action: PomodoroAction::Pause });
        assert_eq!(command_for(TrayAction::TogglePomodoro, &snapshot(None, PomodoroStatus::Running)), pause);
        assert_eq!(command_for(TrayAction::Show, &with_task), None);
        assert_eq!(command_for(TrayAction::Quit, &with_task), None);
    }

    #[test]
    fn the_icon_is_a_template_disc_with_a_cutout() {
        let size = 44u32;
        let px = icon_rgba(size);
        assert_eq!(px.len(), (size * size * 4) as usize);
        assert!(px.chunks(4).all(|p| p[..3] == [0, 0, 0]), "template icons are black; only alpha varies");
        let alpha = |x: u32, y: u32| px[((y * size + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0, "the corner is outside the disc");
        assert_eq!(alpha(10, 22), 255, "inside the disc, left of the K");
        assert_eq!(alpha(16, 22), 0, "the K's stem is cut out");
    }
}
