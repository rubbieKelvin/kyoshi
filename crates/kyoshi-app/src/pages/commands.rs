use super::{command_button, heading};
use crate::format::{Edited, diff_patch, parse_aliases, parse_secs, role_label};
use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use kyoshi_core::{CommandAction, CommandInfo, CommandPatch, Command, CustomCommandSpec, Role};

const ROLES: [Role; 4] = [Role::Everyone, Role::Member, Role::Moderator, Role::Owner];

/// The form state of this view: which command is being edited, and the text boxes. The commands
/// themselves live in the daemon; saving sends a command and the list comes back as an event.
pub struct CommandsForm {
    editing: Option<String>,
    perm: Role,
    aliases: Entity<InputState>,
    user: Entity<InputState>,
    global: Entity<InputState>,
    reply: Entity<InputState>,
    /// Whether the command being edited is a custom one with a single reply action.
    reply_editable: bool,
    new_name: Entity<InputState>,
    new_reply: Entity<InputState>,
    new_perm: Role,
}

fn set(input: &Entity<InputState>, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let text = text.into();
    input.update(cx, |i, cx| i.set_value(text, window, cx));
}

fn report(state: &Entity<AppState>, message: String, cx: &mut App) {
    state.update(cx, |s, cx| {
        s.last_error = Some(message);
        cx.notify();
    });
}

impl CommandsForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        return Self {
            editing: None,
            perm: Role::Everyone,
            aliases: cx.new(|cx| InputState::new(window, cx).placeholder("Aliases, comma separated")),
            user: cx.new(|cx| InputState::new(window, cx).placeholder("Seconds")),
            global: cx.new(|cx| InputState::new(window, cx).placeholder("Seconds")),
            reply: cx.new(|cx| InputState::new(window, cx).placeholder("Reply text")),
            reply_editable: false,
            new_name: cx.new(|cx| InputState::new(window, cx).placeholder("Command name, e.g. socials")),
            new_reply: cx.new(|cx| InputState::new(window, cx).placeholder("What the bot replies in chat")),
            new_perm: Role::Everyone,
        };
    }

    fn begin_edit(&mut self, info: &CommandInfo, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = Some(info.name.clone());
        self.perm = info.permission;
        set(&self.aliases, info.aliases.join(", "), window, cx);
        set(&self.user, info.user_cooldown_secs.to_string(), window, cx);
        set(&self.global, info.global_cooldown_secs.to_string(), window, cx);
        let reply = match info.actions.as_slice() {
            [CommandAction::Reply { text }] if !info.builtin => Some(text.clone()),
            _ => None,
        };
        self.reply_editable = reply.is_some();
        set(&self.reply, reply.unwrap_or_default(), window, cx);
        cx.notify();
    }
}

/// Reads the edit form and sends only what changed.
fn save(form: &Entity<CommandsForm>, state: &Entity<AppState>, info: &CommandInfo, cx: &mut App) {
    let (aliases, user, global, reply, perm, reply_editable) = {
        let f = form.read(cx);
        (
            f.aliases.read(cx).value(),
            f.user.read(cx).value(),
            f.global.read(cx).value(),
            f.reply.read(cx).value(),
            f.perm,
            f.reply_editable,
        )
    };
    let secs = |text: &str, what: &str| parse_secs(text, what);
    let (user, global) = match (secs(&user, "The per-user cooldown"), secs(&global, "The global cooldown")) {
        (Ok(u), Ok(g)) => (u, g),
        (Err(e), _) | (_, Err(e)) => return report(state, e, cx),
    };
    let reply = reply_editable.then(|| reply.trim().to_string());
    if reply.as_deref() == Some("") {
        return report(state, "The reply text can't be empty".into(), cx);
    }
    let edited = Edited { aliases: parse_aliases(&aliases), permission: perm, user_cooldown_secs: user, global_cooldown_secs: global, reply };
    let patch = diff_patch(info, &edited);
    if patch != CommandPatch::default() {
        let name = info.name.clone();
        state.update(cx, |s, cx| {
            s.send(Command::UpdateCommand { name, patch });
            cx.notify();
        });
    }
    form.update(cx, |f, cx| {
        f.editing = None;
        cx.notify();
    });
}

fn add(form: &Entity<CommandsForm>, state: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let (name, reply, perm) = {
        let f = form.read(cx);
        (f.new_name.read(cx).value().trim().to_string(), f.new_reply.read(cx).value().trim().to_string(), f.new_perm)
    };
    if name.is_empty() || reply.is_empty() {
        return report(state, "A new command needs a name and a reply".into(), cx);
    }
    let spec = CustomCommandSpec {
        name,
        aliases: vec![],
        permission: perm,
        user_cooldown_secs: 0,
        global_cooldown_secs: 0,
        actions: vec![CommandAction::Reply { text: reply }],
    };
    state.update(cx, |s, cx| {
        s.send(Command::AddCustomCommand { spec });
        cx.notify();
    });
    let (new_name, new_reply) = {
        let f = form.read(cx);
        (f.new_name.clone(), f.new_reply.clone())
    };
    set(&new_name, "", window, cx);
    set(&new_reply, "", window, cx);
}

fn role_buttons(prefix: &str, current: Role, form: &Entity<CommandsForm>, pick: fn(&mut CommandsForm, Role)) -> impl IntoElement {
    let mut row = h_flex().gap_1();
    for role in ROLES {
        let form = form.clone();
        let button = Button::new(SharedString::from(format!("{prefix}-{role:?}"))).label(role_label(role)).compact();
        let button = if role == current { button.primary() } else { button.ghost() };
        row = row.child(button.on_click(move |_, _, cx| {
            form.update(cx, |f, cx| {
                pick(f, role);
                cx.notify();
            });
        }));
    }
    return row;
}

fn summary(c: &CommandInfo) -> String {
    let mut parts = vec![role_label(c.permission).to_string(), format!("user {}s", c.user_cooldown_secs), format!("global {}s", c.global_cooldown_secs)];
    if !c.aliases.is_empty() {
        parts.push(format!("aliases: {}", c.aliases.iter().map(|a| format!("!{a}")).collect::<Vec<_>>().join(" ")));
    }
    return parts.join(" · ");
}

fn what_it_does(c: &CommandInfo) -> String {
    if c.builtin {
        return c.description.clone();
    }
    return match c.actions.as_slice() {
        [] => "No actions".into(),
        [CommandAction::Reply { text }] => format!("Replies: {text}"),
        many => format!("{} actions (edit the list in the config file)", many.len()),
    };
}

fn edit_panel(c: &CommandInfo, form: &Entity<CommandsForm>, state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let f = form.read(cx);
    let (save_form, save_state, save_info) = (form.clone(), state.clone(), c.clone());
    let cancel_form = form.clone();
    let field = |label: &str, input: &Entity<InputState>| {
        v_flex().gap_1().w(px(180.)).child(Label::new(label.to_string()).secondary("")).child(Input::new(input))
    };
    return v_flex()
        .gap_2()
        .p_3()
        .rounded_md()
        .border_1()
        .child(h_flex().gap_2().items_center().child(Label::new("Who can use it:").secondary("")).child(role_buttons(
            "perm",
            f.perm,
            form,
            |f, r| f.perm = r,
        )))
        .child(h_flex().gap_3().child(field("Per-user cooldown (s)", &f.user)).child(field("Global cooldown (s)", &f.global)).child(
            v_flex().gap_1().flex_1().child(Label::new("Aliases").secondary("")).child(Input::new(&f.aliases)),
        ))
        .when(f.reply_editable, |d| d.child(v_flex().gap_1().child(Label::new("Reply").secondary("")).child(Input::new(&f.reply))))
        .child(
            h_flex()
                .gap_2()
                .child(Button::new("save-command").label("Save").primary().on_click(move |_, _, cx| save(&save_form, &save_state, &save_info, cx)))
                .child(Button::new("cancel-command").label("Cancel").ghost().on_click(move |_, _, cx| {
                    cancel_form.update(cx, |f, cx| {
                        f.editing = None;
                        cx.notify();
                    });
                })),
        );
}

fn command_row(c: &CommandInfo, form: &Entity<CommandsForm>, state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let editing = form.read(cx).editing.as_deref() == Some(c.name.as_str());
    let key = |what: &str| SharedString::from(format!("{what}-cmd-{}", c.name));
    let (toggle_label, toggle) = if c.enabled { ("Disable", false) } else { ("Enable", true) };
    let patch = CommandPatch { enabled: Some(toggle), ..Default::default() };
    let edit = {
        let (form, info) = (form.clone(), c.clone());
        Button::new(key("edit")).label("Edit").ghost().compact().on_click(move |_, window, cx| {
            let info = info.clone();
            form.update(cx, |f, cx| f.begin_edit(&info, window, cx));
        })
    };
    let mut buttons = h_flex().gap_1().child(edit).child(command_button(
        state,
        key("toggle"),
        toggle_label,
        Command::UpdateCommand { name: c.name.clone(), patch },
    ));
    if !c.builtin {
        buttons = buttons.child(command_button(state, key("delete"), "Delete", Command::DeleteCustomCommand { name: c.name.clone() }));
    }
    let mut title = h_flex().gap_2().items_center().child(Label::new(format!("!{}", c.name)));
    if !c.builtin {
        title = title.child(Tag::info().child("custom"));
    }
    if !c.enabled {
        title = title.child(Tag::secondary().child("disabled"));
    }
    return v_flex()
        .id(key("row"))
        .w_full()
        .gap_1()
        .py_2()
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap_3()
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .when(!c.enabled, |d| d.opacity(0.5))
                        .child(title)
                        .child(note(&summary(c)))
                        .child(note(&what_it_does(c))),
                )
                .child(buttons),
        )
        .when(editing, |d| d.child(edit_panel(c, form, state, cx)));
}

fn add_panel(form: &Entity<CommandsForm>, state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let f = form.read(cx);
    let (add_form, add_state) = (form.clone(), state.clone());
    return v_flex()
        .gap_2()
        .child(heading("Add a custom command"))
        .child(
            h_flex()
                .gap_2()
                .child(div().w(px(220.)).child(Input::new(&f.new_name)))
                .child(div().flex_1().child(Input::new(&f.new_reply))),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(Label::new("Who can use it:").secondary(""))
                .child(role_buttons("new-perm", f.new_perm, form, |f, r| f.new_perm = r))
                .child(Button::new("add-command").label("Add").primary().on_click(move |_, window, cx| add(&add_form, &add_state, window, cx))),
        );
}

/// A paragraph that wraps instead of stretching the page.
fn note(text: &str) -> impl IntoElement {
    return div().w_full().min_w_0().child(Label::new(text.to_string()).secondary(""));
}

pub fn commands_page(state: &Entity<AppState>, form: &Entity<CommandsForm>, cx: &App) -> impl IntoElement {
    let commands = &state.read(cx).snapshot.commands;
    let section = |title: &str, builtin: bool, empty: &str| {
        let mut list = v_flex().w_full().min_w_0();
        let mut any = false;
        for c in commands.iter().filter(|c| c.builtin == builtin) {
            any = true;
            list = list.child(command_row(c, form, state, cx));
        }
        if !any {
            list = list.child(note(empty));
        }
        return v_flex().w_full().min_w_0().gap_1().child(heading(title)).child(list);
    };
    return v_flex()
        .id("commands-scroll")
        .w_full()
        .h_full()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .gap_6()
        .p_6()
        .child(Label::new("Commands"))
        .child(note("Changes are saved to your config file and apply straight away. Edits you make to the file by hand are picked up too."))
        .child(add_panel(form, state, cx))
        .child(section("Your commands", false, "None yet. Add one above."))
        .child(section("Built-in commands", true, "They appear once the app is connected to kyoshid."));
}
