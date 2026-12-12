use crate::commands::{build_router, infos};
use crate::config::{CommandOverride, Config, CustomCommand};
use crate::toml_util::set_value;
use kyoshi_core::{CommandError, CommandInfo, CommandPatch, CustomCommandSpec};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use tokio::sync::watch;
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value, value};

/// A change to the command definitions in the config file.
#[derive(Debug, Clone)]
pub enum Edit {
    Update { name: String, patch: CommandPatch },
    Add(CustomCommandSpec),
    Delete(String),
}

struct Inner {
    overrides: HashMap<String, CommandOverride>,
    customs: Vec<CustomCommand>,
    file: Option<PathBuf>,
    last_mtime: Option<SystemTime>,
    generation: u64,
}

/// The editable part of the config: built-in overrides and custom commands. Edits go to the TOML file
/// (keeping its comments and layout) and take effect straight away; changes made to the file by hand
/// are picked up too.
#[derive(Clone)]
pub struct CommandStore {
    inner: Arc<Mutex<Inner>>,
    changed: watch::Sender<u64>,
}

fn invalid(reason: impl ToString) -> CommandError {
    return CommandError::Invalid {
        reason: reason.to_string(),
    };
}

fn mtime(path: &PathBuf) -> Option<SystemTime> {
    return std::fs::metadata(path).and_then(|m| m.modified()).ok();
}

/// Any serde value as a TOML value, e.g. an enum as its snake_case string.
fn to_value<T: Serialize>(v: &T) -> Result<Value, CommandError> {
    return v
        .serialize(toml_edit::ser::ValueSerializer::new())
        .map_err(invalid);
}

fn string_array(items: &[String]) -> Array {
    return items.iter().map(|s| s.as_str()).collect();
}

fn actions_array(actions: &[kyoshi_core::CommandAction]) -> Result<Array, CommandError> {
    let mut arr = Array::new();
    for a in actions {
        let v = to_value(a)?;
        // Inline tables keep each action on one line, as the docs show them.
        match v {
            Value::InlineTable(t) => arr.push(Value::InlineTable(t)),
            other => arr.push(other),
        }
    }

    return Ok(arr);
}

fn set_common(t: &mut Table, patch: &CommandPatch) -> Result<(), CommandError> {
    if let Some(v) = patch.enabled {
        set_value(t, "enabled", Value::from(v));
    }

    if let Some(a) = &patch.aliases {
        set_value(t, "aliases", Value::Array(string_array(a)));
    }

    if let Some(p) = &patch.permission {
        set_value(t, "permission", to_value(p)?);
    }

    if let Some(v) = patch.user_cooldown_secs {
        set_value(t, "user_cooldown_secs", Value::from(v as i64));
    }

    if let Some(v) = patch.global_cooldown_secs {
        set_value(t, "global_cooldown_secs", Value::from(v as i64));
    }

    return Ok(());
}

fn custom_entry<'a>(doc: &'a mut DocumentMut, name: &str) -> Option<&'a mut Table> {
    let list = doc.get_mut("custom_commands")?.as_array_of_tables_mut()?;
    return list.iter_mut().find(|t| {
        t.get("name")
            .and_then(|n| n.as_str())
            .is_some_and(|n| clean(n) == name)
    });
}

fn clean(name: &str) -> String {
    return name.trim().trim_start_matches('!').to_lowercase();
}

fn apply(
    doc: &mut DocumentMut,
    edit: &Edit,
    customs: &[CustomCommand],
    builtin_names: &[String],
) -> Result<(), CommandError> {
    match edit {
        Edit::Update { name, patch } => {
            let name = clean(name);
            if customs.iter().any(|c| clean(&c.name) == name) {
                let Some(t) = custom_entry(doc, &name) else {
                    return Err(CommandError::NotFound);
                };

                set_common(t, patch)?;
                if let Some(actions) = &patch.actions {
                    set_value(t, "actions", Value::Array(actions_array(actions)?));
                }

                return Ok(());
            }

            if !builtin_names.contains(&name) {
                return Err(CommandError::NotFound);
            }

            if patch.actions.is_some() {
                return Err(invalid("built-in commands have no editable actions"));
            }

            let commands = doc.entry("commands").or_insert(Item::Table(Table::new()));
            let Some(commands) = commands.as_table_mut() else {
                return Err(invalid("`commands` in the config file is not a table"));
            };

            commands.set_implicit(true);
            let entry = commands.entry(&name).or_insert(Item::Table(Table::new()));
            let Some(t) = entry.as_table_mut() else {
                return Err(invalid(format!(
                    "`commands.{name}` in the config file is not a table"
                )));
            };

            return set_common(t, patch);
        }

        Edit::Add(spec) => {
            let name = clean(&spec.name);
            if name.is_empty() || name.contains(char::is_whitespace) {
                return Err(invalid("a command name must be one word"));
            }

            let mut t = Table::new();
            t["name"] = value(name);
            if !spec.aliases.is_empty() {
                t["aliases"] = value(string_array(&spec.aliases));
            }

            t["permission"] = Item::Value(to_value(&spec.permission)?);
            if spec.user_cooldown_secs > 0 {
                t["user_cooldown_secs"] = value(spec.user_cooldown_secs as i64);
            }

            if spec.global_cooldown_secs > 0 {
                t["global_cooldown_secs"] = value(spec.global_cooldown_secs as i64);
            }

            t["actions"] = value(actions_array(&spec.actions)?);
            let list = doc
                .entry("custom_commands")
                .or_insert(Item::ArrayOfTables(ArrayOfTables::new()));
            let Some(list) = list.as_array_of_tables_mut() else {
                return Err(invalid(
                    "`custom_commands` in the config file is not a list of tables",
                ));
            };

            list.push(t);
            return Ok(());
        }

        Edit::Delete(name) => {
            let name = clean(name);
            let Some(list) = doc
                .get_mut("custom_commands")
                .and_then(|i| i.as_array_of_tables_mut())
            else {
                return Err(CommandError::NotFound);
            };

            let Some(idx) = list.iter().position(|t| {
                t.get("name")
                    .and_then(|n| n.as_str())
                    .is_some_and(|n| clean(n) == name)
            }) else {
                return Err(CommandError::NotFound);
            };

            list.remove(idx);
            if list.is_empty() {
                doc.remove("custom_commands");
            }

            return Ok(());
        }
    }
}

impl CommandStore {
    pub fn new(config: &Config) -> Self {
        let (changed, _) = watch::channel(0);
        let inner = Inner {
            overrides: config.commands.clone(),
            customs: config.custom_commands.clone(),
            file: None,
            last_mtime: None,
            generation: 0,
        };

        return Self {
            inner: Arc::new(Mutex::new(inner)),
            changed,
        };
    }

    /// Edits are written to this file, and it is watched for changes made by hand. Until it is set,
    /// edits are refused (so tests never touch a real config).
    pub fn attach_file(&self, path: PathBuf) {
        let mut i = self.lock();
        i.last_mtime = mtime(&path);
        i.file = Some(path);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        return self.inner.lock().unwrap_or_else(|e| e.into_inner());
    }

    pub fn definitions(&self) -> (HashMap<String, CommandOverride>, Vec<CustomCommand>) {
        let i = self.lock();
        return (i.overrides.clone(), i.customs.clone());
    }

    pub fn custom(&self, index: usize) -> Option<CustomCommand> {
        return self.lock().customs.get(index).cloned();
    }

    pub fn infos(&self) -> Vec<CommandInfo> {
        let (overrides, customs) = self.definitions();
        return infos(&overrides, &customs);
    }

    /// Fires whenever the definitions change, so the router can rebuild itself.
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        return self.changed.subscribe();
    }

    fn replace(
        &self,
        overrides: HashMap<String, CommandOverride>,
        customs: Vec<CustomCommand>,
        mtime: Option<SystemTime>,
    ) {
        let generation = {
            let mut i = self.lock();
            i.overrides = overrides;
            i.customs = customs;
            i.last_mtime = mtime;
            i.generation += 1;
            i.generation
        };

        let _ = self.changed.send(generation);
    }

    /// Applies an edit to the config file and to the running commands. Nothing is written unless the
    /// result is valid: it must parse, and its command names and aliases must not clash.
    pub fn edit(&self, edit: Edit) -> Result<Vec<CommandInfo>, CommandError> {
        let (path, customs) = {
            let i = self.lock();
            (i.file.clone(), i.customs.clone())
        };

        let Some(path) = path else {
            return Err(invalid("no config file is attached"));
        };

        let _file = crate::config::FILE_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(invalid(format!("reading the config file: {e}"))),
        };

        let mut doc: DocumentMut = text
            .parse()
            .map_err(|e| invalid(format!("the config file is not valid TOML: {e}")))?;
        let builtin_names = crate::commands::builtin_names();
        apply(&mut doc, &edit, &customs, &builtin_names)?;

        let new_text = doc.to_string();
        let config = Config::parse(&new_text, &path).map_err(invalid)?;
        build_router(&config.commands, &config.custom_commands).map_err(invalid)?;

        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| invalid(format!("creating the config folder: {e}")))?;
        }

        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, &new_text)
            .map_err(|e| invalid(format!("writing the config file: {e}")))?;
        std::fs::rename(&tmp, &path)
            .map_err(|e| invalid(format!("replacing the config file: {e}")))?;

        self.replace(config.commands, config.custom_commands, mtime(&path));
        return Ok(self.infos());
    }

    /// Picks up edits made to the file by hand. A file that no longer parses (or whose commands clash)
    /// is ignored with a warning, so the running commands keep working.
    pub fn reload_if_changed(&self) -> Option<Vec<CommandInfo>> {
        let (path, last) = {
            let i = self.lock();
            (i.file.clone()?, i.last_mtime)
        };

        let now = mtime(&path);
        if now == last {
            return None;
        }

        self.lock().last_mtime = now;
        let loaded = Config::load(&path)
            .map_err(|e| e.to_string())
            .and_then(|c| {
                build_router(&c.commands, &c.custom_commands).map_err(|e| e.to_string())?;
                Ok(c)
            });

        let config = match loaded {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("ignoring the edited config file: {e}");
                return None;
            }
        };

        let (overrides, customs) = self.definitions();
        if overrides == config.commands && customs == config.custom_commands {
            return None;
        }

        self.replace(config.commands, config.custom_commands, now);
        tracing::info!("reloaded chat commands from the config file");
        return Some(self.infos());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyoshi_core::{CommandAction, Role};

    const START: &str = "# My Kyoshi config\n[logging]\nlevel = \"debug\"  # chatty while testing\n\n[overlay]\nport = 7878\n";

    fn store_with(text: &str) -> (CommandStore, PathBuf, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, text).unwrap();
        let store = CommandStore::new(&Config::parse(text, &path).unwrap());
        store.attach_file(path.clone());
        return (store, path, dir);
    }

    fn info<'a>(infos: &'a [CommandInfo], name: &str) -> &'a CommandInfo {
        return infos
            .iter()
            .find(|i| i.name == name)
            .unwrap_or_else(|| panic!("no command {name}"));
    }

    fn patch() -> CommandPatch {
        return CommandPatch::default();
    }

    fn spec(name: &str) -> CustomCommandSpec {
        return CustomCommandSpec {
            name: name.into(),
            aliases: vec![],
            permission: Role::Everyone,
            user_cooldown_secs: 0,
            global_cooldown_secs: 0,
            actions: vec![CommandAction::Reply { text: "hi".into() }],
        };
    }

    #[test]
    fn editing_a_builtin_keeps_the_files_comments_and_applies_at_once() {
        let (store, path, _dir) = store_with(START);
        let edit = Edit::Update {
            name: "help".into(),
            patch: CommandPatch {
                global_cooldown_secs: Some(60),
                permission: Some(Role::Moderator),
                ..patch()
            },
        };

        let infos = store.edit(edit).unwrap();
        let help = info(&infos, "help");
        assert_eq!(
            (
                help.global_cooldown_secs,
                help.permission,
                help.user_cooldown_secs
            ),
            (60, Role::Moderator, 300)
        );

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# My Kyoshi config\n"), "{text}");
        assert!(
            text.contains("level = \"debug\"  # chatty while testing"),
            "{text}"
        );
        assert!(
            text.contains("[commands.help]")
                && text.contains("global_cooldown_secs = 60")
                && text.contains("permission = \"moderator\""),
            "{text}"
        );
        let parsed = Config::parse(&text, &path).unwrap();
        assert_eq!(parsed.commands["help"].global_cooldown_secs, Some(60));
    }

    #[test]
    fn a_comment_on_an_edited_command_line_survives() {
        let (store, path, _dir) =
            store_with("[commands.help]\nglobal_cooldown_secs = 300   # rarely\n");
        let edit = Edit::Update {
            name: "help".into(),
            patch: CommandPatch {
                global_cooldown_secs: Some(60),
                ..patch()
            },
        };
        store.edit(edit).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("global_cooldown_secs = 60   # rarely"),
            "{text}"
        );
    }

    #[test]
    fn editing_again_updates_the_same_entry_and_subcommands_work() {
        let (store, path, _dir) = store_with(START);
        let set = |name: &str, p: CommandPatch| {
            store
                .edit(Edit::Update {
                    name: name.into(),
                    patch: p,
                })
                .unwrap()
        };
        set(
            "todo add",
            CommandPatch {
                permission: Some(Role::Moderator),
                ..patch()
            },
        );
        set(
            "todo add",
            CommandPatch {
                user_cooldown_secs: Some(5),
                ..patch()
            },
        );
        let infos = set(
            "TODO ADD",
            CommandPatch {
                aliases: Some(vec!["add".into()]),
                ..patch()
            },
        );
        let add = info(&infos, "todo add");
        assert_eq!(
            (add.permission, add.user_cooldown_secs, add.aliases.clone()),
            (Role::Moderator, 5, vec!["add".to_string()])
        );
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text.matches("todo add").count(),
            1,
            "one table, not three: {text}"
        );
    }

    #[test]
    fn disabling_removes_a_command_from_the_router_and_enabling_restores_it() {
        let (store, _path, _dir) = store_with(START);
        let infos = store
            .edit(Edit::Update {
                name: "jump".into(),
                patch: CommandPatch {
                    enabled: Some(false),
                    ..patch()
                },
            })
            .unwrap();
        assert!(!info(&infos, "jump").enabled);
        let (o, c) = store.definitions();
        let router = build_router(&o, &c).unwrap();
        assert!(!router.defs().any(|d| d.name == "jump"));
        let infos = store
            .edit(Edit::Update {
                name: "jump".into(),
                patch: CommandPatch {
                    enabled: Some(true),
                    ..patch()
                },
            })
            .unwrap();
        assert!(info(&infos, "jump").enabled);
    }

    #[test]
    fn custom_commands_can_be_added_updated_and_deleted() {
        let (store, path, _dir) = store_with(START);
        let mut brb = spec("!BRB");
        brb.permission = Role::Moderator;
        brb.global_cooldown_secs = 10;
        brb.actions = vec![
            CommandAction::SwitchScene {
                scene: "BRB".into(),
            },
            CommandAction::Reply {
                text: "Be right back!".into(),
            },
        ];
        let infos = store.edit(Edit::Add(brb)).unwrap();
        let c = info(&infos, "brb");
        assert!(!c.builtin);
        assert_eq!(
            (c.permission, c.global_cooldown_secs, c.actions.len()),
            (Role::Moderator, 10, 2)
        );
        assert_eq!(store.custom(0).unwrap().name, "brb");

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("# My Kyoshi config") && text.contains("[[custom_commands]]"),
            "{text}"
        );
        assert!(
            text.contains("type = \"switch_scene\"") && text.contains("Be right back!"),
            "{text}"
        );

        let new_actions = vec![CommandAction::Reply {
            text: "Back soon".into(),
        }];
        let infos = store
            .edit(Edit::Update {
                name: "brb".into(),
                patch: CommandPatch {
                    actions: Some(new_actions.clone()),
                    permission: Some(Role::Owner),
                    ..patch()
                },
            })
            .unwrap();
        assert_eq!(
            (
                info(&infos, "brb").actions.clone(),
                info(&infos, "brb").permission
            ),
            (new_actions, Role::Owner)
        );

        let infos = store.edit(Edit::Delete("brb".into())).unwrap();
        assert!(infos.iter().all(|i| i.builtin));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("custom_commands") && text.contains("# My Kyoshi config"),
            "{text}"
        );
        assert_eq!(
            store.edit(Edit::Delete("brb".into())).unwrap_err(),
            CommandError::NotFound
        );
    }

    #[test]
    fn invalid_edits_are_refused_and_leave_the_file_untouched() {
        let (store, path, _dir) = store_with(START);
        let before = std::fs::read_to_string(&path).unwrap();
        let invalid_edit = |e: Edit| matches!(store.edit(e), Err(CommandError::Invalid { .. }));

        assert!(
            invalid_edit(Edit::Add(spec("help"))),
            "clashes with a built-in"
        );
        let mut clash = spec("x");
        clash.aliases = vec!["jump".into()];
        assert!(
            invalid_edit(Edit::Add(clash)),
            "alias clashes with a built-in"
        );
        assert!(invalid_edit(Edit::Add(spec("two words"))));
        assert!(invalid_edit(Edit::Add(spec("  "))));
        let bad_actions = CommandPatch {
            actions: Some(vec![]),
            ..patch()
        };
        assert!(
            invalid_edit(Edit::Update {
                name: "help".into(),
                patch: bad_actions
            }),
            "built-ins have no actions"
        );
        assert_eq!(
            store
                .edit(Edit::Update {
                    name: "nope".into(),
                    patch: patch()
                })
                .unwrap_err(),
            CommandError::NotFound
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

        store.edit(Edit::Add(spec("brb"))).unwrap();
        let after_add = std::fs::read_to_string(&path).unwrap();
        assert!(
            invalid_edit(Edit::Add(spec("BRB"))),
            "same custom name twice"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), after_add);
    }

    #[test]
    fn without_an_attached_file_or_with_a_broken_one_nothing_is_written() {
        let store = CommandStore::new(&Config::default());
        assert!(matches!(
            store.edit(Edit::Delete("x".into())),
            Err(CommandError::Invalid { .. })
        ));

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "this is = not [valid toml").unwrap();
        let store = CommandStore::new(&Config::default());
        store.attach_file(path.clone());
        assert!(matches!(
            store.edit(Edit::Add(spec("brb"))),
            Err(CommandError::Invalid { .. })
        ));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "this is = not [valid toml"
        );
    }

    #[test]
    fn a_missing_config_file_is_created_by_the_first_edit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/config.toml");
        let store = CommandStore::new(&Config::default());
        store.attach_file(path.clone());
        store.edit(Edit::Add(spec("brb"))).unwrap();
        assert!(
            Config::load(&path)
                .unwrap()
                .custom_commands
                .iter()
                .any(|c| c.name == "brb")
        );
    }

    #[test]
    fn edits_notify_subscribers() {
        let (store, _path, _dir) = store_with(START);
        let rx = store.subscribe();
        assert!(!rx.has_changed().unwrap());
        store.edit(Edit::Add(spec("brb"))).unwrap();
        assert!(rx.has_changed().unwrap());
    }

    #[test]
    fn hand_edits_are_picked_up_but_broken_ones_and_our_own_writes_are_not() {
        let (store, path, _dir) = store_with(START);
        assert!(store.reload_if_changed().is_none(), "nothing changed yet");
        store.edit(Edit::Add(spec("brb"))).unwrap();
        assert!(
            store.reload_if_changed().is_none(),
            "our own write is not a hand edit"
        );

        std::thread::sleep(std::time::Duration::from_millis(20));
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{text}\n[commands.wave]\nenabled = false\n")).unwrap();
        let infos = store.reload_if_changed().expect("hand edit reloads");
        assert!(!info(&infos, "wave").enabled);
        assert!(
            info(&infos, "brb").enabled,
            "the rest of the file still applies"
        );

        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, "this is = not [valid toml").unwrap();
        assert!(store.reload_if_changed().is_none());
        assert!(
            !info(&store.infos(), "wave").enabled,
            "the running commands are untouched by a broken file"
        );
        assert!(
            store.reload_if_changed().is_none(),
            "and it doesn't warn again until the file changes"
        );

        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(
            &path,
            "[[custom_commands]]\nname = \"help\"\nactions = []\n",
        )
        .unwrap();
        assert!(
            store.reload_if_changed().is_none(),
            "a name clash is ignored too"
        );
    }
}
