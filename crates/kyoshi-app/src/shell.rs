use crate::daemon::Connection;
use crate::pages::commands::{CommandsForm, commands_page};
use crate::pages::settings::{SettingsForm, settings_page};
use crate::pages::tools::{Inputs, add_notice, add_task, tools_page};
use crate::pages::{chat::chat_page, live::live_page, logs::{LogsForm, logs_page}};
use crate::state::AppState;
use gpui_kit::component::label::Label;
use gpui_kit::component::sidebar::{Sidebar, SidebarHeader, SidebarMenu, SidebarMenuItem};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;
use kyoshi_core::NoticeMode;
use std::time::Duration;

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

    /// For development: `KYOSHI_START_PAGE=chat kyoshi` opens on that view.
    fn from_name(name: &str) -> Option<Page> {
        return Page::ALL.into_iter().find(|p| p.title().to_lowercase().contains(&name.to_lowercase()));
    }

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
    inputs: Inputs,
    commands_form: Entity<CommandsForm>,
    settings_form: Entity<SettingsForm>,
    logs_form: Entity<LogsForm>,
    page: Page,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let inputs = Inputs::new(window, cx);
        let commands_form = cx.new(|cx| CommandsForm::new(window, cx));
        let settings_form = cx.new(|cx| SettingsForm::new(window, cx));
        let logs_form = cx.new(|cx| LogsForm::new(window, cx));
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

        // Enter in the transcript search box searches.
        let search = logs_form.read(cx).search.clone();
        subscriptions.push(cx.subscribe_in(&search, window, |this, input, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                let text = input.read(cx).value().to_string();
                this.state.update(cx, |s, cx| {
                    s.search_logs(text);
                    cx.notify();
                });
            }
        }));

        // The Pomodoro clock and notice lifetimes count down on screen, so redraw once a second; the
        // Logs page also asks for fresh lines every few seconds, unless a search is showing.
        cx.spawn(async move |this, cx| {
            let mut ticks = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                ticks += 1;
                let alive = this.update(cx, |shell, cx| {
                    if shell.page == Page::Logs && ticks % 3 == 0 {
                        shell.state.update(cx, |s, _| {
                            if s.logs.search.trim().is_empty() {
                                s.refresh_logs();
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

        let page = std::env::var("KYOSHI_START_PAGE").ok().and_then(|n| Page::from_name(&n)).unwrap_or(Page::Live);
        state.update(cx, |s, _| s.set_logs_active(page == Page::Logs));
        return Self { state, inputs, commands_form, settings_form, logs_form, page, _subscriptions: subscriptions };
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

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.page == Page::Settings {
            // Fill the boxes with the daemon's current values; it only touches ones that changed.
            let settings = self.state.read(cx).snapshot.settings.clone();
            self.settings_form.update(cx, |f, cx| f.sync(&settings, window, cx));
        }
        let state = self.state.read(cx);
        let status_bar = StatusBar::new()
            .left(connection_tag(&state.connection))
            .right(Label::new(format!("protocol v{}", kyoshi_core::PROTOCOL_VERSION)));

        let menu = SidebarMenu::new().children(Page::ALL.map(|p| {
            SidebarMenuItem::new(p.title())
                .active(self.page == p)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page = p;
                    this.state.update(cx, |s, _| s.set_logs_active(p == Page::Logs));
                    cx.notify();
                }))
        }));
        let sidebar = Sidebar::<SidebarMenu>::new("nav")
            .collapsible(false)
            .header(SidebarHeader::new().child(Label::new("Kyoshi")))
            .child(menu);

        let content = match self.page {
            Page::Live => live_page(&self.state, state).into_any_element(),
            Page::Chat => chat_page(&self.state, cx).into_any_element(),
            Page::Tools => tools_page(&self.state, &self.inputs, cx, now_ms()).into_any_element(),
            Page::Settings => settings_page(&self.state, &self.settings_form, cx).into_any_element(),
            Page::Commands => commands_page(&self.state, &self.commands_form, cx).into_any_element(),
            Page::Logs => logs_page(&self.state, &self.logs_form, cx).into_any_element(),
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
