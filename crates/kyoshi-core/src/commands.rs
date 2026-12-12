use crate::chat::Role;
use crate::obs::ObsAction;
use serde::{Deserialize, Serialize};

/// One step of a chat command. A custom command runs its actions in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandAction {
    Reply {
        text: String,
    },
    SwitchScene {
        scene: String,
    },
    SetSourceVisible {
        scene: String,
        source: String,
        visible: Option<bool>,
    },
    SetFilterEnabled {
        source: String,
        filter: String,
        enabled: Option<bool>,
    },
}

impl CommandAction {
    pub fn obs(&self) -> Option<ObsAction> {
        return match self {
            CommandAction::Reply { .. } => None,
            CommandAction::SwitchScene { scene } => Some(ObsAction::SwitchScene {
                scene: scene.clone(),
            }),
            CommandAction::SetSourceVisible {
                scene,
                source,
                visible,
            } => Some(ObsAction::SetSourceVisible {
                scene: scene.clone(),
                source: source.clone(),
                visible: *visible,
            }),

            CommandAction::SetFilterEnabled {
                source,
                filter,
                enabled,
            } => Some(ObsAction::SetFilterEnabled {
                source: source.clone(),
                filter: filter.clone(),
                enabled: *enabled,
            }),
        };
    }
}

/// A chat command as it currently behaves: built-in defaults with any config overrides applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandInfo {
    /// The name as typed after `!`, including a subcommand: `todo add`.
    pub name: String,
    pub builtin: bool,
    pub enabled: bool,
    pub aliases: Vec<String>,
    pub permission: Role,
    pub user_cooldown_secs: u64,
    pub global_cooldown_secs: u64,
    /// What a custom command does; empty for built-ins.
    pub actions: Vec<CommandAction>,
    pub description: String,
}

/// A change to one command; fields left as `None` keep their current value.
/// `actions` only applies to custom commands.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandPatch {
    pub enabled: Option<bool>,
    pub aliases: Option<Vec<String>>,
    pub permission: Option<Role>,
    pub user_cooldown_secs: Option<u64>,
    pub global_cooldown_secs: Option<u64>,
    pub actions: Option<Vec<CommandAction>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomCommandSpec {
    pub name: String,
    pub aliases: Vec<String>,
    pub permission: Role,
    pub user_cooldown_secs: u64,
    pub global_cooldown_secs: u64,
    pub actions: Vec<CommandAction>,
}
