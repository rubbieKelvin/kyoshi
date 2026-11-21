use crate::daemon::Connection;
use crate::state::AppState;
use gpui_kit::component::label::Label;
use gpui_kit::component::sidebar::{Sidebar, SidebarHeader, SidebarMenu, SidebarMenuItem};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;
use kyoshi_core::{ObsStatus, PomodoroPhase, PomodoroStatus, StateSnapshot};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Live,
    Chat,
    Tools,
    Commands,
    Logs,
    Settings,
}

impl Page {
    const ALL: [Page; 6] = [Page::Live, Page::Chat, Page::Tools, Page::Commands, Page::Logs, Page::Settings];

    fn title(self) -> &'static str {
        return match self {
            Page::Live => "Live",
            Page::Chat => "Chat",
            Page::Tools => "Stream tools",
            Page::Commands => "Commands",
            Page::Logs => "Logs",
            Page::Settings => "Settings",
        };
    }
}

pub struct Shell {
    state: Entity<AppState>,
    page: Page,
    _observe: Subscription,
}

impl Shell {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        return Self { state, page: Page::Live, _observe: observe };
    }
}

fn connection_tag(c: &Connection) -> Tag {
    return match c {
        Connection::Connected => Tag::success().child("Connected"),
        Connection::Connecting => Tag::secondary().child("Connecting"),
        Connection::Disconnected { .. } => Tag::danger().child("Daemon offline"),
        Connection::VersionMismatch { .. } => Tag::warning().child("Version mismatch"),
    };
}

fn connection_detail(c: &Connection) -> String {
    return match c {
        Connection::Connected => "Attached to kyoshid".into(),
        Connection::Connecting => "Looking for kyoshid".into(),
        Connection::Disconnected { reason } => format!("{reason}. Start it with `kyoshid`; the app reconnects by itself."),
        Connection::VersionMismatch { server, client } => {
            format!("kyoshid speaks protocol {server} but this app speaks {client}. Update whichever is older.")
        }
    };
}

fn row(label: &str, value: impl Into<SharedString>) -> impl IntoElement {
    return h_flex()
        .justify_between()
        .gap_4()
        .child(Label::new(label.to_string()).secondary(""))
        .child(Label::new(value));
}

fn pomodoro_line(s: &StateSnapshot) -> String {
    let p = &s.pomodoro;
    let phase = match p.phase {
        PomodoroPhase::Focus => "Focus",
        PomodoroPhase::ShortBreak => "Short break",
        PomodoroPhase::LongBreak => "Long break",
    };
    let status = match p.status {
        PomodoroStatus::Idle => "ready",
        PomodoroStatus::Running => "running",
        PomodoroStatus::Paused => "paused",
    };
    return format!("{phase}, {status} (round {}/{})", p.round, p.rounds_before_long);
}

fn obs_line(s: &StateSnapshot) -> String {
    let status = match s.obs.status {
        ObsStatus::Disabled => "not enabled",
        ObsStatus::Disconnected => "disconnected",
        ObsStatus::Connecting => "connecting",
        ObsStatus::Connected => "connected",
    };
    return match &s.obs.scene {
        Some(scene) => format!("{status}, scene {scene}"),
        None => status.to_string(),
    };
}

fn live_page(state: &AppState) -> impl IntoElement {
    let s = &state.snapshot;
    let active = s
        .todo
        .active
        .and_then(|id| s.todo.tasks.iter().find(|t| t.id == id))
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "none".into());
    let pending = s.todo.tasks.iter().filter(|t| !t.done).count();
    let mut page = v_flex()
        .w_full()
        .gap_3()
        .p_6()
        .child(Label::new("Live"))
        .child(Label::new(connection_detail(&state.connection)).secondary(""))
        .child(row("OBS", obs_line(s)))
        .child(row(
            "YouTube quota",
            format!("{} of {} units left (reserve {})", s.quota.remaining(), s.quota.budget, s.quota.reserve),
        ))
        .child(row("Pomodoro", pomodoro_line(s)))
        .child(row("Mascot", if s.mascot.enabled { "viewers can control it" } else { "kill switch on" }))
        .child(row("To-do", format!("{pending} open, active: {active}")))
        .child(row("Notices", s.notices.len().to_string()))
        .child(row("Chat messages", s.chat.len().to_string()));
    if let Some(e) = &state.last_error {
        page = page.child(Tag::danger().child(format!("Last command failed: {e}")));
    }
    return page;
}

fn placeholder_page(title: &str) -> impl IntoElement {
    return v_flex()
        .w_full()
        .gap_2()
        .p_6()
        .child(Label::new(title.to_string()))
        .child(Label::new("This view is built in the next milestone.").secondary(""));
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let status_bar = StatusBar::new()
            .left(connection_tag(&state.connection))
            .right(Label::new(format!("protocol v{}", kyoshi_core::PROTOCOL_VERSION)));

        let menu = SidebarMenu::new().children(Page::ALL.map(|p| {
            SidebarMenuItem::new(p.title())
                .active(self.page == p)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page = p;
                    cx.notify();
                }))
        }));
        let sidebar = Sidebar::<SidebarMenu>::new("nav")
            .collapsible(false)
            .header(SidebarHeader::new().child(Label::new("Kyoshi")))
            .child(menu);

        let content = match self.page {
            Page::Live => live_page(state).into_any_element(),
            other => placeholder_page(other.title()).into_any_element(),
        };

        return v_flex()
            .size_full()
            .bg(cx.theme().background)
            .child(h_flex().flex_1().min_h_0().child(sidebar).child(v_flex().flex_1().h_full().justify_start().child(content)))
            .child(status_bar);
    }
}
