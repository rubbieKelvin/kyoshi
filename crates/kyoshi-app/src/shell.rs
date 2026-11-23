use crate::daemon::Connection;
use crate::pages::commands::{CommandsForm, commands_page};
use crate::pages::settings::{SettingsForm, settings_page};
use crate::pages::tools::{Inputs, add_notice, add_task, tools_page};
use crate::pages::{chat::chat_page, diagnostics::diagnostics_page, overview::{overview_page, save_session}, sessions::{SessionsForm, sessions_page}};
use crate::state::{AppState, HistoryPage};
use gpui_kit::component::input::InputState;
use gpui_kit::component::label::Label;
use gpui_kit::component::sidebar::{Sidebar, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;
use kyoshi_core::{NoticeMode, SessionId};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Chat,
    Tools,
    Sessions,
    Commands,
    Settings,
    Diagnostics,
}

impl Page {
    const ALL: [Page; 7] = [Page::Overview, Page::Chat, Page::Tools, Page::Sessions, Page::Commands, Page::Settings, Page::Diagnostics];
    /// The pages that act on the open session.
    const STREAM: [Page; 3] = [Page::Overview, Page::Chat, Page::Tools];
    const KYOSHI: [Page; 4] = [Page::Sessions, Page::Commands, Page::Settings, Page::Diagnostics];

    /// For development: `KYOSHI_START_PAGE=chat kyoshi` opens on that view.
    fn from_name(name: &str) -> Option<Page> {
        return Page::ALL.into_iter().find(|p| p.title().to_lowercase().contains(&name.to_lowercase()));
    }

    fn title(self) -> &'static str {
        return match self {
            Page::Overview => "Overview",
            Page::Chat => "Chat",
            Page::Tools => "Stream tools",
            Page::Sessions => "Sessions",
            Page::Commands => "Commands",
            Page::Settings => "Settings",
            Page::Diagnostics => "Diagnostics",
        };
    }

    fn history(self) -> Option<HistoryPage> {
        return match self {
            Page::Sessions => Some(HistoryPage::Sessions),
            Page::Diagnostics => Some(HistoryPage::Diagnostics),
            _ => None,
        };
    }
}

pub struct Shell {
    state: Entity<AppState>,
    inputs: Inputs,
    commands_form: Entity<CommandsForm>,
    settings_form: Entity<SettingsForm>,
    sessions_form: Entity<SessionsForm>,
    page: Page,
    /// The open session's title and topic as last put in the boxes, so a daemon change refills them
    /// but typing isn't overwritten.
    synced_session: Option<(SessionId, String, String)>,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let inputs = Inputs::new(window, cx);
        let commands_form = cx.new(|cx| CommandsForm::new(window, cx));
        let settings_form = cx.new(|cx| SettingsForm::new(window, cx));
        let sessions_form = cx.new(|cx| SessionsForm::new(window, cx));
        let mut subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.observe(&commands_form, |_, _, cx| cx.notify()),
            cx.observe(&settings_form, |_, _, cx| cx.notify()),
        ];

        // Enter in a text box submits it.
        subscriptions.push(cx.subscribe_in(&inputs.task, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                add_task(&this.state, &this.inputs, window, cx);
            }
        }));
        for input in [inputs.notice.clone(), inputs.minutes.clone()] {
            subscriptions.push(cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    add_notice(&this.state, &this.inputs, NoticeMode::Scroll, window, cx);
                }
            }));
        }

        for input in [inputs.session_title.clone(), inputs.session_topic.clone()] {
            subscriptions.push(cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    save_session(&this.state, &this.inputs, cx);
                }
            }));
        }

        // Enter in the transcript search box searches.
        let search = sessions_form.read(cx).search.clone();
        subscriptions.push(cx.subscribe_in(&search, window, |this, input, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                let text = input.read(cx).value().to_string();
                this.state.update(cx, |s, cx| {
                    s.search_transcript(text);
                    cx.notify();
                });
            }
        }));

        // The Pomodoro clock, the stream's running time and notice lifetimes count down on screen, so
        // redraw once a second; the history pages also ask for fresh lines every few seconds, unless a
        // search is showing.
        cx.spawn(async move |this, cx| {
            let mut ticks = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                ticks += 1;
                let alive = this.update(cx, |shell, cx| {
                    if shell.page.history().is_some() && ticks % 3 == 0 {
                        shell.state.update(cx, |s, _| {
                            if s.sessions.search.trim().is_empty() {
                                s.refresh_history();
                            }
                        });
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        let page = std::env::var("KYOSHI_START_PAGE").ok().and_then(|n| Page::from_name(&n)).unwrap_or(Page::Overview);
        state.update(cx, |s, _| s.set_history_page(page.history()));
        return Self { state, inputs, commands_form, settings_form, sessions_form, page, synced_session: None, _subscriptions: subscriptions };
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

pub fn connection_detail(c: &Connection) -> String {
    return match c {
        Connection::Connected => "Attached to kyoshid".into(),
        Connection::Connecting => "Looking for kyoshid".into(),
        Connection::Disconnected { reason } => format!("{reason}. Start it with `kyoshid`; the app reconnects by itself."),
        Connection::VersionMismatch { server, client } => {
            format!("kyoshid speaks protocol {server} but this app speaks {client}. Update whichever is older.")
        }
    };
}

pub fn now_ms() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    return since.as_millis() as i64;
}

fn set_text(input: &Entity<InputState>, text: String, window: &mut Window, cx: &mut App) {
    input.update(cx, |i, cx| i.set_value(text, window, cx));
}

impl Shell {
    /// Refills the title and topic boxes when the open session or its saved values change.
    fn sync_session_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let info = &self.state.read(cx).snapshot.session.info;
        let now = (info.id, info.title.clone(), info.topic.clone());
        if self.synced_session.as_ref() == Some(&now) {
            return;
        }
        set_text(&self.inputs.session_title, now.1.clone(), window, cx);
        set_text(&self.inputs.session_topic, now.2.clone(), window, cx);
        self.synced_session = Some(now);
    }

    fn menu(&self, pages: &[Page], cx: &mut Context<Self>) -> SidebarMenu {
        return SidebarMenu::new().children(pages.iter().map(|&p| {
            SidebarMenuItem::new(p.title()).active(self.page == p).on_click(cx.listener(move |this, _, _, cx| {
                this.page = p;
                this.state.update(cx, |s, _| s.set_history_page(p.history()));
                cx.notify();
            }))
        }));
    }
}

/// The open session, always in view: which stream the stream pages are changing, and whether it's live.
fn session_pill(state: &AppState, now_ms: i64) -> impl IntoElement {
    let info = &state.snapshot.session.info;
    return v_flex()
        .gap_1()
        .child(Label::new("Kyoshi"))
        .child(h_flex().gap_2().items_center().child(crate::pages::status_tag(info, now_ms)))
        .child(Label::new(crate::format::session_name(info)).secondary(""));
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.page == Page::Settings {
            // Fill the boxes with the daemon's current values; it only touches ones that changed.
            let settings = self.state.read(cx).snapshot.settings.clone();
            self.settings_form.update(cx, |f, cx| f.sync(&settings, window, cx));
        }
        self.sync_session_inputs(window, cx);
        let stream_menu = self.menu(&Page::STREAM, cx);
        let kyoshi_menu = self.menu(&Page::KYOSHI, cx);
        let now = now_ms();
        let state = self.state.read(cx);
        let status_bar = StatusBar::new()
            .left(connection_tag(&state.connection))
            .right(Label::new(format!("protocol v{}", kyoshi_core::PROTOCOL_VERSION)));

        let sidebar = Sidebar::<SidebarGroup<SidebarMenu>>::new("nav")
            .collapsible(false)
            .header(SidebarHeader::new().child(session_pill(state, now)))
            .child(SidebarGroup::new("This stream").child(stream_menu))
            .child(SidebarGroup::new("Kyoshi").child(kyoshi_menu));

        let content = match self.page {
            Page::Overview => overview_page(&self.state, state, &self.inputs, now).into_any_element(),
            Page::Chat => chat_page(&self.state, cx).into_any_element(),
            Page::Tools => tools_page(&self.state, &self.inputs, cx, now).into_any_element(),
            Page::Sessions => sessions_page(&self.state, &self.sessions_form, cx).into_any_element(),
            Page::Commands => commands_page(&self.state, &self.commands_form, cx).into_any_element(),
            Page::Settings => settings_page(&self.state, &self.settings_form, cx).into_any_element(),
            Page::Diagnostics => diagnostics_page(&self.state, cx).into_any_element(),
        };
        let banner = state.last_error.as_ref().map(|e| {
            let app = self.state.clone();
            h_flex()
                .w_full()
                .gap_2()
                .px_6()
                .py_2()
                .items_center()
                .child(Tag::danger().child(format!("Command failed: {e}")))
                .child(Button::new("dismiss-error").label("Dismiss").ghost().compact().on_click(move |_, _, cx| {
                    app.update(cx, |s, cx| {
                        s.last_error = None;
                        cx.notify();
                    });
                }))
        });

        return v_flex()
            .size_full()
            .bg(cx.theme().background)
            .child(
                h_flex().flex_1().min_h_0().child(sidebar).child(
                    v_flex().flex_1().h_full().min_h_0().min_w_0().justify_start().children(banner).child(content),
                ),
            )
            .child(status_bar);
    }
}
