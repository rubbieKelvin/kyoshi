use super::{command_button, heading, note};
use crate::format::{groups, obs_line, parse_setting, range_hint, sign_in_line, youtube_line};
use crate::hotkeys::{Registration, pretty_binding};
use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use kyoshi_core::{
    AuthAccount, AuthEntry, Command, Secret, SecretKind, SettingApply, SettingInfo, SettingKind, SettingValue, SignInStatus,
};
use std::collections::HashMap;

const OVERLAYS: [(&str, &str); 5] = [
    ("Chat", "chat"),
    ("To-do list", "todo"),
    ("Notice ticker", "ticker"),
    ("Pomodoro", "pomodoro"),
    ("Mascot", "mascot"),
];

/// Shown in the accounts block rather than the generic list.
const CLIENT_ID_KEY: &str = "youtube.client_id";

pub fn overlay_url(port: u16, name: &str) -> String {
    return format!("http://127.0.0.1:{port}/overlay/{name}");
}

/// The text boxes on this page: one per number or text setting, and two for secrets. The settings
/// themselves live in the daemon; a box is refilled whenever the daemon's value for it changes.
pub struct SettingsForm {
    inputs: HashMap<String, Entity<InputState>>,
    synced: HashMap<String, String>,
    google_secret: Entity<InputState>,
    obs_password: Entity<InputState>,
    deepseek_key: Entity<InputState>,
}

fn set_text(input: &Entity<InputState>, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let text = text.into();
    input.update(cx, |i, cx| i.set_value(text, window, cx));
}

fn report(state: &Entity<AppState>, message: String, cx: &mut App) {
    state.update(cx, |s, cx| {
        s.last_error = Some(message);
        cx.notify();
    });
}

fn send(state: &Entity<AppState>, command: Command, cx: &mut App) {
    state.update(cx, |s, cx| {
        s.send(command);
        cx.notify();
    });
}

impl SettingsForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        return Self {
            inputs: HashMap::new(),
            synced: HashMap::new(),
            google_secret: cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("Paste the client secret")),
            obs_password: cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("OBS WebSocket password")),
            deepseek_key: cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("DeepSeek API key")),
        };
    }

    /// Makes a box for each setting that needs one and fills in values that changed in the daemon.
    pub fn sync(&mut self, settings: &[SettingInfo], window: &mut Window, cx: &mut Context<Self>) {
        for info in settings.iter().filter(|s| s.editable && !matches!(s.kind, SettingKind::Bool | SettingKind::Choice { .. })) {
            let input = match self.inputs.get(&info.key) {
                Some(i) => i.clone(),
                None => {
                    let i = cx.new(|cx| InputState::new(window, cx));
                    self.inputs.insert(info.key.clone(), i.clone());
                    i
                }
            };
            let text = info.value.display();
            if self.synced.get(&info.key) != Some(&text) {
                set_text(&input, text.clone(), window, cx);
                self.synced.insert(info.key.clone(), text);
            }
        }
    }
}

fn copy_button(id: impl Into<ElementId>, text: String) -> Button {
    return Button::new(id).label("Copy").ghost().compact().on_click(move |_, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
    });
}

fn url_row(id: &str, label: &str, url: String) -> impl IntoElement {
    return h_flex()
        .w_full()
        .gap_3()
        .items_center()
        .child(div().w(px(130.)).child(Label::new(label.to_string())))
        .child(div().flex_1().child(Label::new(url.clone()).secondary("")))
        .child(copy_button(SharedString::from(format!("copy-{id}")), url));
}

fn status_row(label: &str, value: String, hint: &str) -> impl IntoElement {
    return v_flex()
        .w_full()
        .min_w_0()
        .gap_1()
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .justify_between()
                .gap_4()
                .child(Label::new(label.to_string()))
                .child(div().min_w_0().child(Label::new(value))),
        )
        .child(note(hint));
}

fn save_setting(state: &Entity<AppState>, form: &Entity<SettingsForm>, info: &SettingInfo, cx: &mut App) {
    let text = form.read(cx).inputs.get(&info.key).map(|i| i.read(cx).value()).unwrap_or_default();
    match parse_setting(&info.kind, &text) {
        Ok(value) => send(state, Command::SetSetting { key: info.key.clone(), value }, cx),
        Err(e) => report(state, format!("{}: {e}", info.label), cx),
    }
}

/// One setting: its name, what it does, and the control that fits its kind.
fn setting_row(info: &SettingInfo, form: &Entity<SettingsForm>, state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let key = |what: &str| SharedString::from(format!("{what}-{}", info.key));
    let mut title = h_flex().gap_2().items_center().child(Label::new(info.label.clone()));
    if info.apply == SettingApply::Restart {
        title = title.child(Tag::warning().child("needs restart"));
    }
    if info.customised {
        title = title.child(Tag::secondary().child("changed"));
    }

    let control: AnyElement = match (&info.kind, info.editable) {
        (_, false) => Label::new(info.value.display()).secondary("").into_any_element(),
        (SettingKind::Bool, true) => {
            let on = info.value == SettingValue::Bool(true);
            let (st, k) = (state.clone(), info.key.clone());
            let button = Button::new(key("toggle")).label(if on { "On" } else { "Off" }).compact();
            let button = if on { button.primary() } else { button.ghost() };
            button.on_click(move |_, _, cx| send(&st, Command::SetSetting { key: k.clone(), value: SettingValue::Bool(!on) }, cx)).into_any_element()
        }
        (SettingKind::Choice { options }, true) => {
            let mut row = h_flex().gap_1();
            for option in options {
                let (st, k, v) = (state.clone(), info.key.clone(), option.clone());
                let current = info.value == SettingValue::Text(option.clone());
                let button = Button::new(SharedString::from(format!("choice-{}-{option}", info.key))).label(option.clone()).compact();
                let button = if current { button.primary() } else { button.ghost() };
                row = row.child(button.on_click(move |_, _, cx| send(&st, Command::SetSetting { key: k.clone(), value: SettingValue::Text(v.clone()) }, cx)));
            }
            row.into_any_element()
        }
        (_, true) => {
            let input = form.read(cx).inputs.get(&info.key).cloned();
            let (st, fm, i) = (state.clone(), form.clone(), info.clone());
            h_flex()
                .gap_2()
                .items_center()
                .child(div().w(px(220.)).when_some(input, |d, input| d.child(Input::new(&input))))
                .child(Button::new(key("save")).label("Save").compact().on_click(move |_, _, cx| save_setting(&st, &fm, &i, cx)))
                .when(info.customised, |d| d.child(command_button(state, key("reset"), "Reset", Command::ResetSetting { key: info.key.clone() })))
                .when_some(range_hint(&info.kind), |d, hint| d.child(Label::new(hint).secondary("")))
                .into_any_element()
        }
    };
    return v_flex()
        .w_full()
        .min_w_0()
        .gap_1()
        .py_1()
        .child(title)
        .when(!info.description.is_empty(), |d| d.child(note(&info.description)))
        .child(control);
}

/// A secret box: the value goes to the daemon's Keychain and is never shown again.
fn secret_row(
    id: &'static str,
    label: &str,
    kind: SecretKind,
    stored: bool,
    input: &Entity<InputState>,
    state: &Entity<AppState>,
) -> impl IntoElement {
    let (st, field) = (state.clone(), input.clone());
    let save = Button::new(SharedString::from(format!("save-{id}"))).label("Save").compact().on_click(move |_, window, cx| {
        let text = field.read(cx).value().trim().to_string();
        if text.is_empty() {
            return report(&st, "There is nothing to save yet".into(), cx);
        }
        send(&st, Command::SetSecret { kind, value: Secret::new(text) }, cx);
        set_text(&field, "", window, cx);
    });
    return v_flex()
        .gap_1()
        .py_1()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(Label::new(label.to_string()))
                .child(if stored { Tag::success().child("stored in the Keychain") } else { Tag::secondary().child("not set") }),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().w(px(260.)).child(Input::new(input)))
                .child(save)
                .when(stored, |d| d.child(command_button(state, SharedString::from(format!("clear-{id}")), "Clear", Command::ClearSecret { kind }))),
        );
}

fn account_row(label: &str, id: &'static str, account: AuthAccount, entry: &AuthEntry, state: &Entity<AppState>) -> impl IntoElement {
    let signed_in = entry.status == SignInStatus::SignedIn;
    let (verb, tag) = match entry.status {
        SignInStatus::SignedIn => ("Sign in again", Tag::success().child("signed in")),
        SignInStatus::SigningIn => ("Start over", Tag::info().child("waiting for the browser")),
        SignInStatus::Failed => ("Try again", Tag::danger().child("failed")),
        SignInStatus::SignedOut => ("Sign in", Tag::secondary().child("signed out")),
    };
    let button = command_button(state, SharedString::from(format!("signin-{id}")), verb, Command::SignIn { account });
    return v_flex()
        .w_full()
        .min_w_0()
        .gap_1()
        .py_1()
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .items_center()
                .child(Label::new(label.to_string()))
                .child(tag)
                .child(div().flex_1())
                .child(button)
                .when(signed_in, |d| d.child(command_button(state, SharedString::from(format!("signout-{id}")), "Sign out", Command::SignOut { account }))),
        )
        .child(note(&sign_in_line(entry)));
}

fn accounts_section(state: &Entity<AppState>, form: &Entity<SettingsForm>, cx: &App) -> impl IntoElement {
    let app = state.read(cx);
    let s = &app.snapshot;
    let f = form.read(cx);
    let client_id = s.settings.iter().find(|i| i.key == CLIENT_ID_KEY).cloned();
    let id_row = client_id.map(|info| {
        let input = f.inputs.get(CLIENT_ID_KEY).cloned();
        let (st, fm, i) = (state.clone(), form.clone(), info.clone());
        v_flex()
            .gap_1()
            .py_1()
            .child(Label::new(info.label.clone()))
            .child(note(&info.description))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().w(px(420.)).when_some(input, |d, input| d.child(Input::new(&input))))
                    .child(Button::new("save-client-id").label("Save").compact().on_click(move |_, _, cx| save_setting(&st, &fm, &i, cx))),
            )
    });
    return v_flex()
        .gap_3()
        .child(heading("Google account and YouTube"))
        .child(note("Create an OAuth client of type Desktop app in Google Cloud, enter its ID and secret here, then sign in. The streamer account reads your chat; the bot account is a separate Google account that replies."))
        .children(id_row)
        .child(secret_row("google-secret", "Google client secret", SecretKind::GoogleClientSecret, s.secrets.google_client_secret, &f.google_secret, state))
        .child(account_row("Your account", "streamer", AuthAccount::Streamer, &s.auth.streamer, state))
        .child(account_row("Bot account", "bot", AuthAccount::Bot, &s.auth.bot, state))
        .child(status_row("Chat connection", youtube_line(&s.youtube), "Press Connect when you go live. Quota costs 1 unit per look."))
        .child(
            h_flex()
                .gap_2()
                .child(command_button(state, "connect-youtube", "Connect now", Command::ConnectYoutube))
                .child(command_button(state, "disconnect-youtube", "Disconnect", Command::DisconnectYoutube)),
        );
}

fn groups_section(state: &Entity<AppState>, form: &Entity<SettingsForm>, cx: &App) -> impl IntoElement {
    let app = state.read(cx);
    let s = &app.snapshot;
    let f = form.read(cx);
    let mut out = v_flex().gap_6();
    for (group, items) in groups(&s.settings) {
        let mut section = v_flex().gap_1().child(heading(&group));
        if group == "OBS" {
            section = section
                .child(status_row("Connection", obs_line(&s.obs), "Enable the WebSocket server in OBS (Tools, WebSocket Server Settings)."))
                .child(secret_row("obs-password", "OBS WebSocket password", SecretKind::ObsPassword, s.secrets.obs_password, &f.obs_password, state));
        }
        if group == "Voice log" {
            section = section.child(secret_row("deepseek-key", "DeepSeek API key", SecretKind::DeepseekKey, s.secrets.deepseek_key, &f.deepseek_key, state));
        }
        let mut shown = 0;
        for info in items.into_iter().filter(|i| i.key != CLIENT_ID_KEY) {
            shown += 1;
            section = section.child(setting_row(info, form, state, cx));
        }
        if shown > 0 || group == "OBS" || group == "Voice log" {
            out = out.child(section);
        }
    }
    return out;
}

fn hotkeys_section(state: &AppState) -> impl IntoElement {
    let mut rows = v_flex().gap_2();
    for h in state.hotkey_status() {
        let (value, hint) = match &h.registration {
            Registration::Active => (pretty_binding(&h.binding), "Active in every app".to_string()),
            Registration::Unbound => ("not set".to_string(), "Set one above to use it".to_string()),
            Registration::Failed(why) => (pretty_binding(&h.binding), format!("Not registered: {why}")),
        };
        rows = rows.child(status_row(h.action.label(), value, &hint));
    }
    for e in [&state.hotkey_error, &state.tray_error].into_iter().flatten() {
        rows = rows.child(note(e));
    }
    return v_flex().gap_2().child(heading("Hotkey status")).child(rows);
}

pub fn settings_page(state: &Entity<AppState>, form: &Entity<SettingsForm>, cx: &App) -> impl IntoElement {
    let app = state.read(cx);
    let mut overlays = v_flex().gap_2();
    for (label, name) in OVERLAYS {
        overlays = overlays.child(url_row(name, label, overlay_url(app.snapshot.info.overlay_port, name)));
    }
    return v_flex()
        .id("settings-scroll")
        .w_full()
        .h_full()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .gap_6()
        .p_6()
        .child(Label::new("Settings"))
        .child(note("Everything is saved to your config file and applies straight away, except settings tagged \"needs restart\"."))
        .child(accounts_section(state, form, cx))
        .child(groups_section(state, form, cx))
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(command_button(state, "restart-daemon", "Restart kyoshid", Command::RestartDaemon))
                .child(Label::new("Applies the settings tagged \"needs restart\". The app reconnects by itself.").secondary("")),
        )
        .child(
            v_flex()
                .gap_2()
                .child(heading("Overlay URLs"))
                .child(note("Add each as a Browser Source in OBS."))
                .child(overlays),
        )
        .child(hotkeys_section(app))
        .child(
            v_flex()
                .gap_2()
                .child(heading("Audio input and model"))
                .child(note("Choosing the microphone and the summary model arrives with the voice log.")),
        );
}

#[cfg(test)]
mod tests {
    // Not `super::*`: that would import GPUI's own `test` macro over the standard `#[test]`.
    use super::overlay_url;

    #[test]
    fn overlay_urls_use_the_daemons_port() {
        assert_eq!(overlay_url(7878, "chat"), "http://127.0.0.1:7878/overlay/chat");
        assert_eq!(overlay_url(9000, "pomodoro"), "http://127.0.0.1:9000/overlay/pomodoro");
    }
}
