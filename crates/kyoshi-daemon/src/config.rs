use kyoshi_core::{NoticeMode, Role};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("reading {path}: {source}")]
    Read { path: PathBuf, source: std::io::Error },
    #[error("parsing {path}: {source}")]
    Parse { path: PathBuf, source: toml::de::Error },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Config {
    pub logging: LoggingConfig,
    pub overlay: OverlayConfig,
    pub youtube: YouTubeConfig,
    pub commands: HashMap<String, CommandOverride>,
    pub notices: NoticesConfig,
    pub pomodoro: PomodoroConfig,
    pub mascot: MascotConfig,
    pub quota: QuotaConfig,
    pub bot: BotConfig,
    pub data_dir: PathBuf,
    pub socket_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct LoggingConfig {
    pub level: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct OverlayConfig {
    pub port: u16,
}

/// Defaults for notices added from chat; `default_secs = 0` means they never expire.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct NoticesConfig {
    pub default_mode: NoticeMode,
    pub default_secs: u64,
    pub max_active: usize,
}

impl Default for NoticesConfig {
    fn default() -> Self {
        return Self { default_mode: NoticeMode::Scroll, default_secs: 600, max_active: 8 };
    }
}

/// YouTube's default is 10,000 units a day. Replies stop once fewer than `reserve` units remain.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct QuotaConfig {
    pub daily_budget: u32,
    pub reserve: u32,
}

impl Default for QuotaConfig {
    fn default() -> Self {
        return Self { daily_budget: 10_000, reserve: 1_000 };
    }
}

/// The bot posts at most one message per `min_interval_secs`; up to `queue_cap` may wait.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct BotConfig {
    pub min_interval_secs: f64,
    pub queue_cap: usize,
}

impl Default for BotConfig {
    fn default() -> Self {
        return Self { min_interval_secs: 2.0, queue_cap: 10 };
    }
}

/// `gap_secs` is the minimum time between any two mascot actions; `queue_cap` how many may wait.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct MascotConfig {
    pub enabled: bool,
    pub gap_secs: f64,
    pub queue_cap: usize,
}

impl Default for MascotConfig {
    fn default() -> Self {
        return Self { enabled: true, gap_secs: 3.0, queue_cap: 5 };
    }
}

/// Lengths are in minutes and may be fractional. Announcing in chat costs quota, so it is off by default.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct PomodoroConfig {
    pub focus_minutes: f64,
    pub short_break_minutes: f64,
    pub long_break_minutes: f64,
    pub rounds_before_long: u32,
    pub auto_start_next: bool,
    pub announce_in_chat: bool,
}

impl Default for PomodoroConfig {
    fn default() -> Self {
        return Self {
            focus_minutes: 25.0,
            short_break_minutes: 5.0,
            long_break_minutes: 15.0,
            rounds_before_long: 4,
            auto_start_next: true,
            announce_in_chat: false,
        };
    }
}

/// `[commands.<name>]` adjusts a built-in command; unset fields keep their defaults.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CommandOverride {
    pub enabled: Option<bool>,
    pub aliases: Option<Vec<String>>,
    pub permission: Option<Role>,
    pub user_cooldown_secs: Option<u64>,
    pub global_cooldown_secs: Option<u64>,
    pub queue_cap: Option<usize>,
}

/// Ingest starts only when `client_id` is set. A blank `live_chat_id` means the active broadcast.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct YouTubeConfig {
    pub client_id: Option<String>,
    pub live_chat_id: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        return Self { logging: LoggingConfig::default(), overlay: OverlayConfig::default(), youtube: YouTubeConfig::default(), commands: HashMap::new(), notices: NoticesConfig::default(), pomodoro: PomodoroConfig::default(), mascot: MascotConfig::default(), quota: QuotaConfig::default(), bot: BotConfig::default(), data_dir: default_dir("data"), socket_path: kyoshi_core::paths::socket_path() };
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        return Self { level: "info".into() };
    }
}

impl Default for OverlayConfig {
    fn default() -> Self {
        return Self { port: 7878 };
    }
}

fn default_dir(name: &str) -> PathBuf {
    return kyoshi_core::paths::app_support_dir().join(name);
}

/// `KYOSHI_CONFIG` overrides the default location.
pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("KYOSHI_CONFIG") {
        return PathBuf::from(p);
    }
    return kyoshi_core::paths::app_support_dir().join("config.toml");
}

impl Config {
    pub fn parse(text: &str, path: &Path) -> Result<Self, ConfigError> {
        return toml::from_str(text).map_err(|source| ConfigError::Parse { path: path.to_path_buf(), source });
    }

    /// A missing file yields defaults; a malformed one is an error.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(text) => return Self::parse(&text, path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => return Err(ConfigError::Read { path: path.to_path_buf(), source }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::parse("", Path::new("c")).unwrap(), Config::default());
    }

    #[test]
    fn partial_override_keeps_other_defaults() {
        let c = Config::parse("[overlay]\nport = 9000\n", Path::new("c")).unwrap();
        assert_eq!(c.overlay.port, 9000);
        assert_eq!(c.logging.level, "info");
    }

    #[test]
    fn command_overrides_parse() {
        let c = Config::parse("[commands.help]\nglobal_cooldown_secs = 60\npermission = \"member\"\nenabled = false\n", Path::new("c")).unwrap();
        let h = &c.commands["help"];
        assert_eq!((h.global_cooldown_secs, h.permission, h.enabled), (Some(60), Some(Role::Member), Some(false)));
    }

    #[test]
    fn missing_file_is_defaults_and_bad_toml_errors() {
        assert_eq!(Config::load(Path::new("/nonexistent/kyoshi.toml")).unwrap(), Config::default());
        assert!(matches!(Config::parse("overlay = 3", Path::new("c")), Err(ConfigError::Parse { .. })));
    }
}
