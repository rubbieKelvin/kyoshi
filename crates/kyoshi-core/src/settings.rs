use serde::{Deserialize, Serialize};

/// A configuration value as the app edits it. Which variant a setting uses follows its `SettingKind`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SettingValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

// Config values are never NaN, so equality is total in practice.
impl Eq for SettingValue {}
impl Eq for SettingKind {}

impl SettingValue {
    /// The value as the text a form shows.
    pub fn display(&self) -> String {
        return match self {
            SettingValue::Bool(b) => b.to_string(),
            SettingValue::Int(i) => i.to_string(),
            SettingValue::Float(f) => f.to_string(),
            SettingValue::Text(t) => t.clone(),
        };
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingKind {
    Bool,
    Int {
        min: i64,
        max: i64,
    },
    Float {
        min: f64,
        max: f64,
    },
    Text,
    /// One of a fixed list, such as a log level.
    Choice {
        options: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingApply {
    /// Takes effect as soon as it is saved.
    Live,
    /// Needs kyoshid restarted.
    Restart,
}

/// One configuration key, as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingInfo {
    /// The dotted path in the config file, such as `pomodoro.focus_minutes`.
    pub key: String,
    pub group: String,
    pub label: String,
    pub description: String,
    pub kind: SettingKind,
    pub value: SettingValue,
    pub default: SettingValue,
    pub apply: SettingApply,
    /// False for settings that are shown but must be changed in the file (for example the data folder).
    pub editable: bool,
    /// Whether the config file sets this key itself, rather than the default being in effect.
    pub customised: bool,
}
