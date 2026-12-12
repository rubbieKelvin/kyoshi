use kyoshi_core::{CommandAction, HotkeyBindings, NoticeMode, Role};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("reading {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("parsing {path}: {source}")]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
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
    pub obs: ObsConfig,
    pub voice: VoiceConfig,
    pub sessions: SessionsConfig,
    pub summary: SummaryConfig,
    pub screen: ScreenContextConfig,
    pub theme: ThemeConfig,
    pub hotkeys: HotkeyBindings,
    pub custom_commands: Vec<CustomCommand>,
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
        return Self {
            default_mode: NoticeMode::Scroll,
            default_secs: 600,
            max_active: 8,
        };
    }
}

/// obs-websocket 5 (built into OBS 28+). The password is kept in the Keychain, not here:
/// run `KYOSHI_OBS_PASSWORD=... kyoshid auth obs`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct ObsConfig {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
}

impl Default for ObsConfig {
    fn default() -> Self {
        return Self {
            enabled: false,
            host: "127.0.0.1".into(),
            port: 4455,
        };
    }
}

/// The voice log: `kyoshi-stt` listens to the microphone only while a broadcast is live and the log is
/// not paused. `helper_path` overrides where the helper binary is looked for.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct VoiceConfig {
    pub enabled: bool,
    pub locale: String,
    pub helper_path: Option<String>,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        return Self {
            enabled: true,
            locale: "en-US".into(),
            helper_path: None,
        };
    }
}

/// How streams start and end. With `auto`, reading a live broadcast's chat takes the planned session
/// live, and the session ends once no broadcast has been read for `rejoin_minutes`; a broadcast found
/// within that window joins the same session. Without it, the app's Start and End buttons do both.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct SessionsConfig {
    pub auto: bool,
    pub rejoin_minutes: f64,
}

impl Default for SessionsConfig {
    fn default() -> Self {
        return Self {
            auto: true,
            rejoin_minutes: 10.0,
        };
    }
}

/// How the overlays look: a `preset` (dark, light or contrast) and any overrides on top of it.
/// Values that aren't safe CSS fall back to the preset, so a typo in the file can't break the overlays.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub preset: String,
    pub font_family: Option<String>,
    pub font_scale_percent: Option<u32>,
    pub text_color: Option<String>,
    pub accent: Option<String>,
    pub panel_background: Option<String>,
    pub corner_radius: Option<u32>,
    pub text_shadow: Option<bool>,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        return Self {
            preset: "dark".into(),
            font_family: None,
            font_scale_percent: None,
            text_color: None,
            accent: None,
            panel_background: None,
            corner_radius: None,
            text_shadow: None,
        };
    }
}

impl ThemeConfig {
    pub fn resolve(&self) -> kyoshi_core::Theme {
        use kyoshi_core::theme::is_safe_css;
        let base = kyoshi_core::Theme::preset(&self.preset);
        let css = |over: &Option<String>, base: String| {
            over.as_ref()
                .filter(|v| is_safe_css(v))
                .map(|v| v.trim().to_string())
                .unwrap_or(base)
        };
        return kyoshi_core::Theme {
            font_family: css(&self.font_family, base.font_family),
            font_scale_percent: self
                .font_scale_percent
                .unwrap_or(base.font_scale_percent)
                .clamp(50, 200),
            text_color: css(&self.text_color, base.text_color),
            accent: css(&self.accent, base.accent),
            panel_background: css(&self.panel_background, base.panel_background),
            corner_radius: self.corner_radius.unwrap_or(base.corner_radius).min(40),
            text_shadow: self.text_shadow.unwrap_or(base.text_shadow),
        };
    }
}

/// The DeepSeek summariser. Rates are US dollars per million tokens (peak-hour prices, so the spend
/// shown is never an underestimate); the API key lives in the Keychain.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct SummaryConfig {
    pub model: String,
    pub base_url: String,
    pub timeout_secs: u64,
    /// How often a rolling summary is written while there is something new to summarise.
    pub interval_minutes: f64,
    /// How long an answer to `!whatsup` or `!about` stays on screen.
    pub answer_seconds: u32,
    pub rate_input_hit: f64,
    pub rate_input_miss: f64,
    pub rate_output: f64,
}

impl Default for SummaryConfig {
    fn default() -> Self {
        return Self {
            model: "deepseek-flash".into(),
            base_url: "https://api.deepseek.com".into(),
            timeout_secs: 30,
            interval_minutes: 5.0,
            answer_seconds: 12,
            rate_input_hit: 0.006,
            rate_input_miss: 0.30,
            rate_output: 1.20,
        };
    }
}

/// A chat command defined in the config: `[[custom_commands]]` with a list of actions, e.g.
/// `actions = [{ type = "switch_scene", scene = "BRB" }, { type = "reply", text = "Be right back!" }]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CustomCommand {
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default = "everyone")]
    pub permission: Role,
    #[serde(default)]
    pub user_cooldown_secs: u64,
    #[serde(default)]
    pub global_cooldown_secs: u64,
    pub actions: Vec<CommandAction>,
}

fn everyone() -> Role {
    return Role::Everyone;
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
        return Self {
            daily_budget: 10_000,
            reserve: 1_000,
        };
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
        return Self {
            min_interval_secs: 2.0,
            queue_cap: 10,
        };
    }
}

/// `gap_secs` is the minimum time between any two mascot actions; `queue_cap` how many may wait.
/// `live_speech_cooldown_secs` is the minimum time between speech bubbles outside BRB mode.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct MascotConfig {
    pub enabled: bool,
    pub gap_secs: f64,
    pub queue_cap: usize,
    pub live_speech_cooldown_secs: f64,
}

impl Default for MascotConfig {
    fn default() -> Self {
        return Self {
            enabled: true,
            gap_secs: 3.0,
            queue_cap: 5,
            live_speech_cooldown_secs: 40.0,
        };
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

/// Periodic compressed screen capture and vision-model context extraction.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct ScreenContextConfig {
    pub enabled: bool,
    pub interval_secs: u64,
    pub max_width: u32,
    pub jpeg_quality: u8,
    pub capture_in_brb: bool,
    pub provider_url: String,
    pub model: String,
}

impl Default for ScreenContextConfig {
    fn default() -> Self {
        return Self {
            enabled: false,
            interval_secs: 180,
            max_width: 960,
            jpeg_quality: 65,
            capture_in_brb: false,
            provider_url: "https://generativelanguage.googleapis.com/v1beta/openai".into(),
            model: "gemini-2.5-flash".into(),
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
    /// Look for a live broadcast this often while none is being read; 0 means only on request.
    pub auto_connect_secs: u64,
}

impl Default for Config {
    fn default() -> Self {
        return Self {
            logging: LoggingConfig::default(),
            overlay: OverlayConfig::default(),
            youtube: YouTubeConfig::default(),
            commands: HashMap::new(),
            notices: NoticesConfig::default(),
            pomodoro: PomodoroConfig::default(),
            mascot: MascotConfig::default(),
            quota: QuotaConfig::default(),
            bot: BotConfig::default(),
            obs: ObsConfig::default(),
            voice: VoiceConfig::default(),
            sessions: SessionsConfig::default(),
            summary: SummaryConfig::default(),
            screen: ScreenContextConfig::default(),
            theme: ThemeConfig::default(),
            hotkeys: HotkeyBindings::default(),
            custom_commands: Vec::new(),
            data_dir: default_dir("data"),
            socket_path: kyoshi_core::paths::socket_path(),
        };
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        return Self {
            level: "info".into(),
        };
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

/// Held while the config file is read, changed and written back, so edits from different parts of the
/// daemon can't overwrite each other.
pub static FILE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `KYOSHI_CONFIG` overrides the default location.
pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("KYOSHI_CONFIG") {
        return PathBuf::from(p);
    }

    return kyoshi_core::paths::app_support_dir().join("config.toml");
}

impl Config {
    pub fn parse(text: &str, path: &Path) -> Result<Self, ConfigError> {
        return toml::from_str(text).map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            source,
        });
    }

    /// A missing file yields defaults; a malformed one is an error.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(text) => return Self::parse(&text, path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_path_buf(),
                    source,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyoshi_core::ObsAction;

    #[test]
    fn themes_start_from_a_preset_and_apply_overrides_safely() {
        let c = Config::parse("[theme]\npreset = \"light\"\naccent = \"#00aa88\"\nfont_scale_percent = 500\ncorner_radius = 99\npanel_background = \"red; } body { display:none\"\n", Path::new("c")).unwrap();
        let t = c.theme.resolve();
        assert_eq!(t.text_color, "#111111", "light preset");
        assert_eq!(t.accent, "#00aa88", "override wins");
        assert_eq!(
            (t.font_scale_percent, t.corner_radius),
            (200, 40),
            "out-of-range values are clamped"
        );
        assert_eq!(
            t.panel_background,
            kyoshi_core::Theme::preset("light").panel_background,
            "unsafe CSS falls back to the preset"
        );
        assert_eq!(
            Config::default().theme.resolve(),
            kyoshi_core::Theme::default()
        );
        assert_eq!(
            ThemeConfig {
                preset: "nonsense".into(),
                ..ThemeConfig::default()
            }
            .resolve(),
            kyoshi_core::Theme::default(),
            "an unknown preset is dark"
        );
    }

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(
            Config::parse("", Path::new("c")).unwrap(),
            Config::default()
        );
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
        assert_eq!(
            (h.global_cooldown_secs, h.permission, h.enabled),
            (Some(60), Some(Role::Member), Some(false))
        );
    }

    #[test]
    fn obs_and_custom_commands_parse_from_toml() {
        let text = r#"
            [obs]
            enabled = true
            port = 4456

            [[custom_commands]]
            name = "brb"
            aliases = ["away"]
            permission = "moderator"
            global_cooldown_secs = 10
            actions = [
              { type = "switch_scene", scene = "BRB" },
              { type = "set_source_visible", scene = "Main", source = "Webcam", visible = false },
              { type = "set_filter_enabled", source = "Webcam", filter = "Blur" },
              { type = "reply", text = "Be right back!" },
            ]
        "#;
        let c = Config::parse(text, Path::new("c")).unwrap();
        assert_eq!(
            (c.obs.enabled, c.obs.port, c.obs.host.as_str()),
            (true, 4456, "127.0.0.1")
        );
        let brb = &c.custom_commands[0];
        assert_eq!(
            (
                brb.permission,
                brb.global_cooldown_secs,
                brb.user_cooldown_secs
            ),
            (Role::Moderator, 10, 0)
        );
        assert_eq!(
            brb.actions[0].obs(),
            Some(ObsAction::SwitchScene {
                scene: "BRB".into()
            })
        );
        assert_eq!(
            brb.actions[1].obs(),
            Some(ObsAction::SetSourceVisible {
                scene: "Main".into(),
                source: "Webcam".into(),
                visible: Some(false)
            })
        );
        assert_eq!(
            brb.actions[2].obs(),
            Some(ObsAction::SetFilterEnabled {
                source: "Webcam".into(),
                filter: "Blur".into(),
                enabled: None
            }),
            "no enabled value means toggle"
        );
        assert_eq!(brb.actions[3].obs(), None);
    }

    #[test]
    fn hotkeys_have_defaults_and_can_be_partly_overridden_or_unbound() {
        let d = Config::default().hotkeys;
        assert_eq!(
            (d.tick_task.as_str(), d.start_pomodoro.as_str()),
            ("ctrl+alt+cmd+d", "ctrl+alt+cmd+p")
        );
        let c = Config::parse(
            "[hotkeys]\ntick_task = \"cmd+shift+t\"\nstart_pomodoro = \"\"\n",
            Path::new("c"),
        )
        .unwrap();
        assert_eq!(
            (
                c.hotkeys.tick_task.as_str(),
                c.hotkeys.start_pomodoro.as_str()
            ),
            ("cmd+shift+t", "")
        );
        let c = Config::parse("[hotkeys]\ntick_task = \"cmd+shift+t\"\n", Path::new("c")).unwrap();
        assert_eq!(
            c.hotkeys.start_pomodoro, "ctrl+alt+cmd+p",
            "an unset binding keeps its default"
        );
    }

    #[test]
    fn custom_command_defaults_and_errors() {
        let c = Config::parse(
            "[[custom_commands]]\nname = \"x\"\nactions = []\n",
            Path::new("c"),
        )
        .unwrap();
        assert_eq!(c.custom_commands[0].permission, Role::Everyone);
        assert!(!Config::default().obs.enabled);
        let bad = "[[custom_commands]]\nname = \"x\"\nactions = [{ type = \"launch_missiles\" }]\n";
        assert!(matches!(
            Config::parse(bad, Path::new("c")),
            Err(ConfigError::Parse { .. })
        ));
    }

    #[test]
    fn missing_file_is_defaults_and_bad_toml_errors() {
        assert_eq!(
            Config::load(Path::new("/nonexistent/kyoshi.toml")).unwrap(),
            Config::default()
        );
        assert!(matches!(
            Config::parse("overlay = 3", Path::new("c")),
            Err(ConfigError::Parse { .. })
        ));
    }
}
