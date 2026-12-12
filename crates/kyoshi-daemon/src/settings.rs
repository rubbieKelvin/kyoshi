use crate::config::{Config, FILE_LOCK};
use crate::runtime::Runtime;
use crate::toml_util::set_value;
use kyoshi_core::{
    CommandError, DaemonInfo, Event, SettingApply, SettingInfo, SettingKind, SettingValue,
};

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tokio::sync::watch;
use toml_edit::{DocumentMut, Item, Table, Value};

const FILE_POLL: Duration = Duration::from_secs(2);

/// One configuration key: how it is shown, validated, and read back from the loaded config.
struct Spec {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    description: &'static str,
    kind: SettingKind,
    apply: SettingApply,
    editable: bool,
    /// Extra check on a text value, beyond its kind.
    check: Option<fn(&str) -> Result<(), &'static str>>,
    get: fn(&Config) -> SettingValue,
}

fn spec(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    description: &'static str,
    kind: SettingKind,
    apply: SettingApply,
    get: fn(&Config) -> SettingValue,
) -> Spec {
    return Spec {
        key,
        group,
        label,
        description,
        kind,
        apply,
        editable: true,
        check: None,
        get,
    };
}

/// A text setting holding a CSS colour or font list, checked so it can't carry anything but a value.
fn css(
    key: &'static str,
    label: &'static str,
    description: &'static str,
    get: fn(&Config) -> SettingValue,
) -> Spec {
    let mut s = spec(
        key,
        "Overlay theme",
        label,
        description,
        SettingKind::Text,
        SettingApply::Live,
        get,
    );
    s.check = Some(|v| {
        if kyoshi_core::theme::is_safe_css(v) {
            Ok(())
        } else {
            Err("can only use letters, digits and # % . , / ( ) - _ quotes and spaces")
        }
    });

    return s;
}

fn choice(options: &[&str]) -> SettingKind {
    return SettingKind::Choice {
        options: options.iter().map(|o| o.to_string()).collect(),
    };
}

/// Every key in the config file that is meant to be edited, except the chat commands (which have
/// their own editor). The order is the order the app shows them in.
fn specs() -> Vec<Spec> {
    use SettingApply::{Live, Restart};
    use SettingKind::{Bool, Float, Int, Text};
    let int = |min, max| Int { min, max };
    let float = |min, max| Float { min, max };
    let mut data_dir = spec(
        "data_dir",
        "General",
        "Data folder",
        "Where the database lives. Moving it starts a fresh one, so change it in the config file if you really mean to.",
        Text,
        Restart,
        |c| SettingValue::Text(c.data_dir.display().to_string()),
    );
    data_dir.editable = false;
    return vec![
        spec(
            "logging.level",
            "General",
            "Log level",
            "How much kyoshid writes to its log.",
            choice(&["error", "warn", "info", "debug", "trace"]),
            Restart,
            |c| SettingValue::Text(c.logging.level.clone()),
        ),
        spec(
            "overlay.port",
            "General",
            "Overlay port",
            "The port the overlay pages are served on. OBS Browser Sources use it, so update their URLs if you change it.",
            int(1024, 65535),
            Restart,
            |c| SettingValue::Int(i64::from(c.overlay.port)),
        ),
        data_dir,
        spec(
            "youtube.client_id",
            "YouTube",
            "Google client ID",
            "From your Google Cloud OAuth client (type Desktop app).",
            Text,
            Live,
            |c| SettingValue::Text(c.youtube.client_id.clone().unwrap_or_default()),
        ),
        spec(
            "youtube.live_chat_id",
            "YouTube",
            "Live chat ID",
            "Leave blank to follow your active broadcast. Set it to read one specific chat.",
            Text,
            Live,
            |c| SettingValue::Text(c.youtube.live_chat_id.clone().unwrap_or_default()),
        ),
        spec(
            "youtube.auto_connect_secs",
            "YouTube",
            "Look for a live broadcast every (seconds)",
            "0 means only when you press Connect. Each look costs 1 quota unit.",
            int(0, 86_400),
            Live,
            |c| SettingValue::Int(c.youtube.auto_connect_secs as i64),
        ),
        spec(
            "sessions.auto",
            "Sessions",
            "Start and end streams automatically",
            "Goes live when Kyoshi reads a live broadcast's chat, and ends the stream once no broadcast has been read for the time below. Off: use Start stream and End stream.",
            Bool,
            Live,
            |c| SettingValue::Bool(c.sessions.auto),
        ),
        spec(
            "sessions.rejoin_minutes",
            "Sessions",
            "Rejoin window (minutes)",
            "A broadcast found this soon after the last one went away continues the same stream.",
            float(0.0, 240.0),
            Live,
            |c| SettingValue::Float(c.sessions.rejoin_minutes),
        ),
        spec(
            "bot.min_interval_secs",
            "Bot",
            "Seconds between bot messages",
            "The bot never posts faster than this.",
            float(0.0, 60.0),
            Live,
            |c| SettingValue::Float(c.bot.min_interval_secs),
        ),
        spec(
            "bot.queue_cap",
            "Bot",
            "Bot queue length",
            "How many replies may wait to be posted.",
            int(1, 100),
            Restart,
            |c| SettingValue::Int(c.bot.queue_cap as i64),
        ),
        spec(
            "quota.daily_budget",
            "Quota",
            "Daily YouTube quota",
            "Units per day for your Google Cloud project (10,000 unless you were granted more).",
            int(100, 1_000_000),
            Live,
            |c| SettingValue::Int(i64::from(c.quota.daily_budget)),
        ),
        spec(
            "quota.reserve",
            "Quota",
            "Quota reserve",
            "Bot replies stop when fewer than this many units remain.",
            int(0, 1_000_000),
            Live,
            |c| SettingValue::Int(i64::from(c.quota.reserve)),
        ),
        spec(
            "notices.default_mode",
            "Notices",
            "Notices added from chat",
            "How a notice from `!notice` is shown.",
            choice(&["scroll", "static"]),
            Live,
            |c| SettingValue::Text(format!("{:?}", c.notices.default_mode).to_lowercase()),
        ),
        spec(
            "notices.default_secs",
            "Notices",
            "Chat notices last (seconds)",
            "0 means until removed.",
            int(0, 86_400),
            Live,
            |c| SettingValue::Int(c.notices.default_secs as i64),
        ),
        spec(
            "notices.max_active",
            "Notices",
            "Most notices at once",
            "The oldest is dropped beyond this.",
            int(1, 50),
            Live,
            |c| SettingValue::Int(c.notices.max_active as i64),
        ),
        spec(
            "pomodoro.focus_minutes",
            "Pomodoro",
            "Focus (minutes)",
            "",
            float(0.1, 240.0),
            Live,
            |c| SettingValue::Float(c.pomodoro.focus_minutes),
        ),
        spec(
            "pomodoro.short_break_minutes",
            "Pomodoro",
            "Short break (minutes)",
            "",
            float(0.1, 120.0),
            Live,
            |c| SettingValue::Float(c.pomodoro.short_break_minutes),
        ),
        spec(
            "pomodoro.long_break_minutes",
            "Pomodoro",
            "Long break (minutes)",
            "",
            float(0.1, 240.0),
            Live,
            |c| SettingValue::Float(c.pomodoro.long_break_minutes),
        ),
        spec(
            "pomodoro.rounds_before_long",
            "Pomodoro",
            "Focus rounds before a long break",
            "",
            int(1, 12),
            Live,
            |c| SettingValue::Int(i64::from(c.pomodoro.rounds_before_long)),
        ),
        spec(
            "pomodoro.auto_start_next",
            "Pomodoro",
            "Start the next phase automatically",
            "Otherwise each phase waits for Start.",
            Bool,
            Live,
            |c| SettingValue::Bool(c.pomodoro.auto_start_next),
        ),
        spec(
            "pomodoro.announce_in_chat",
            "Pomodoro",
            "Announce phases in chat",
            "Costs quota: one bot message per phase change.",
            Bool,
            Live,
            |c| SettingValue::Bool(c.pomodoro.announce_in_chat),
        ),
        spec(
            "mascot.enabled",
            "Mascot",
            "Viewers can control the mascot",
            "The same switch as the kill switch on the Stream tools page.",
            Bool,
            Live,
            |c| SettingValue::Bool(c.mascot.enabled),
        ),
        spec(
            "mascot.gap_secs",
            "Mascot",
            "Seconds between actions",
            "At most one mascot action plays per this many seconds.",
            float(0.0, 60.0),
            Live,
            |c| SettingValue::Float(c.mascot.gap_secs),
        ),
        spec(
            "mascot.queue_cap",
            "Mascot",
            "Actions that may wait",
            "Further requests are dropped.",
            int(0, 50),
            Live,
            |c| SettingValue::Int(c.mascot.queue_cap as i64),
        ),
        spec(
            "mascot.live_speech_cooldown_secs",
            "Mascot",
            "Seconds between speech bubbles (live)",
            "Outside BRB mode, the mascot waits at least this long before speaking again.",
            float(0.0, 600.0),
            Live,
            |c| SettingValue::Float(c.mascot.live_speech_cooldown_secs),
        ),
        spec(
            "obs.enabled",
            "OBS",
            "Control OBS",
            "Connects to OBS's WebSocket server.",
            Bool,
            Live,
            |c| SettingValue::Bool(c.obs.enabled),
        ),
        spec("obs.host", "OBS", "OBS host", "", Text, Live, |c| {
            SettingValue::Text(c.obs.host.clone())
        }),
        spec(
            "obs.port",
            "OBS",
            "OBS port",
            "",
            int(1, 65535),
            Live,
            |c| SettingValue::Int(i64::from(c.obs.port)),
        ),
        spec(
            "voice.enabled",
            "Voice log",
            "Voice log",
            "Listens to the microphone and transcribes it while you are live, so the stream can be summarised.",
            Bool,
            Live,
            |c| SettingValue::Bool(c.voice.enabled),
        ),
        spec(
            "voice.locale",
            "Voice log",
            "Spoken language",
            "The language you speak, such as en-US.",
            Text,
            Live,
            |c| SettingValue::Text(c.voice.locale.clone()),
        ),
        spec(
            "summary.interval_minutes",
            "Voice log",
            "Summary every (minutes)",
            "How often a rolling summary is written while you are talking.",
            float(1.0, 60.0),
            Live,
            |c| SettingValue::Float(c.summary.interval_minutes),
        ),
        spec(
            "summary.answer_seconds",
            "Voice log",
            "Answer on screen for (seconds)",
            "How long the answer to !whatsup or !about stays on the overlay.",
            int(3, 120),
            Live,
            |c| SettingValue::Int(i64::from(c.summary.answer_seconds)),
        ),
        spec(
            "summary.model",
            "Voice log",
            "Summary model",
            "The DeepSeek model that writes the summaries.",
            Text,
            Live,
            |c| SettingValue::Text(c.summary.model.clone()),
        ),
        spec(
            "summary.rate_input_hit",
            "Voice log",
            "Price: cached input",
            "US dollars per million tokens; used for the spend estimate.",
            float(0.0, 1000.0),
            Live,
            |c| SettingValue::Float(c.summary.rate_input_hit),
        ),
        spec(
            "summary.rate_input_miss",
            "Voice log",
            "Price: input",
            "US dollars per million tokens; used for the spend estimate.",
            float(0.0, 1000.0),
            Live,
            |c| SettingValue::Float(c.summary.rate_input_miss),
        ),
        spec(
            "summary.rate_output",
            "Voice log",
            "Price: output",
            "US dollars per million tokens; used for the spend estimate.",
            float(0.0, 1000.0),
            Live,
            |c| SettingValue::Float(c.summary.rate_output),
        ),
        spec(
            "screen.enabled",
            "Screen context",
            "Enable periodic screen context",
            "Captures compressed screenshots while live so the AI Director understands what is on screen.",
            Bool,
            Live,
            |c| SettingValue::Bool(c.screen.enabled),
        ),
        spec(
            "screen.interval_secs",
            "Screen context",
            "Capture every (seconds)",
            "How often to capture and analyze a screenshot while live.",
            int(30, 1800),
            Live,
            |c| SettingValue::Int(c.screen.interval_secs as i64),
        ),
        spec(
            "screen.max_width",
            "Screen context",
            "Target width (px)",
            "Screenshots are scaled down to this max width (~960 produces ~960x540 on 16:9).",
            int(320, 1920),
            Live,
            |c| SettingValue::Int(i64::from(c.screen.max_width)),
        ),
        spec(
            "screen.jpeg_quality",
            "Screen context",
            "JPEG quality",
            "Lower quality makes uploads smaller and faster (20-95).",
            int(20, 95),
            Live,
            |c| SettingValue::Int(i64::from(c.screen.jpeg_quality)),
        ),
        spec(
            "screen.capture_in_brb",
            "Screen context",
            "Capture during BRB",
            "When off, automatic captures pause while BRB mode is active.",
            Bool,
            Live,
            |c| SettingValue::Bool(c.screen.capture_in_brb),
        ),
        spec(
            "screen.provider_url",
            "Screen context",
            "Vision API base URL",
            "OpenAI-compatible /v1 endpoint (e.g. Gemini, OpenAI, or local Ollama http://127.0.0.1:11434/v1).",
            Text,
            Live,
            |c| SettingValue::Text(c.screen.provider_url.clone()),
        ),
        spec(
            "screen.model",
            "Screen context",
            "Vision model",
            "Vision-capable model name (e.g. gemini-2.5-flash, gpt-4o-mini, qwen2.5vl).",
            Text,
            Live,
            |c| SettingValue::Text(c.screen.model.clone()),
        ),
        spec(
            "theme.preset",
            "Overlay theme",
            "Preset",
            "A starting look. Anything set below overrides it.",
            choice(&["dark", "light", "contrast"]),
            Live,
            |c| SettingValue::Text(c.theme.preset.to_lowercase()),
        ),
        spec(
            "theme.font_scale_percent",
            "Overlay theme",
            "Text size (%)",
            "Scales everything on the overlays. 100 is normal.",
            int(50, 200),
            Live,
            |c| SettingValue::Int(i64::from(c.theme.resolve().font_scale_percent)),
        ),
        css(
            "theme.font_family",
            "Font family",
            "A CSS font list such as Inter, sans-serif.",
            |c| SettingValue::Text(c.theme.resolve().font_family),
        ),
        css(
            "theme.text_color",
            "Text colour",
            "For example #ffffff or rgb(255 255 255).",
            |c| SettingValue::Text(c.theme.resolve().text_color),
        ),
        css(
            "theme.accent",
            "Accent colour",
            "Highlights, the Pomodoro focus ring and the answer card.",
            |c| SettingValue::Text(c.theme.resolve().accent),
        ),
        css(
            "theme.panel_background",
            "Panel background",
            "Behind cards and banners; a translucent colour such as rgb(10 12 18 / 0.82) works well.",
            |c| SettingValue::Text(c.theme.resolve().panel_background),
        ),
        spec(
            "theme.corner_radius",
            "Overlay theme",
            "Corner radius",
            "In pixels.",
            int(0, 40),
            Live,
            |c| SettingValue::Int(i64::from(c.theme.resolve().corner_radius)),
        ),
        spec(
            "theme.text_shadow",
            "Overlay theme",
            "Text shadow",
            "Helps text stay readable over busy video.",
            Bool,
            Live,
            |c| SettingValue::Bool(c.theme.resolve().text_shadow),
        ),
        spec(
            "hotkeys.tick_task",
            "Hotkeys",
            "Tick off the active task",
            "For example ctrl+alt+cmd+d. Leave blank for none.",
            Text,
            Live,
            |c| SettingValue::Text(c.hotkeys.tick_task.clone()),
        ),
        spec(
            "hotkeys.toggle_voice",
            "Hotkeys",
            "Pause or resume the voice log",
            "For example ctrl+alt+cmd+m. Leave blank for none.",
            Text,
            Live,
            |c| SettingValue::Text(c.hotkeys.toggle_voice.clone()),
        ),
        spec(
            "hotkeys.start_pomodoro",
            "Hotkeys",
            "Start the Pomodoro",
            "For example ctrl+alt+cmd+p. Leave blank for none.",
            Text,
            Live,
            |c| SettingValue::Text(c.hotkeys.start_pomodoro.clone()),
        ),
    ];
}

fn invalid(reason: impl ToString) -> CommandError {
    return CommandError::Invalid {
        reason: reason.to_string(),
    };
}

/// Checks a value against a setting's kind and returns it in the form the file stores.
fn validate(s: &Spec, v: &SettingValue) -> Result<SettingValue, CommandError> {
    let name = s.label;
    return match (&s.kind, v) {
        (SettingKind::Bool, SettingValue::Bool(b)) => Ok(SettingValue::Bool(*b)),
        (SettingKind::Int { min, max }, SettingValue::Int(i)) if (*min..=*max).contains(i) => {
            Ok(SettingValue::Int(*i))
        }

        (SettingKind::Int { min, max }, SettingValue::Int(_)) => {
            Err(invalid(format!("{name} must be between {min} and {max}")))
        }

        (SettingKind::Float { min, max }, SettingValue::Float(f))
            if f.is_finite() && (*min..=*max).contains(f) =>
        {
            Ok(SettingValue::Float(*f))
        }

        (SettingKind::Float { min, max }, SettingValue::Int(i))
            if (*min..=*max).contains(&(*i as f64)) =>
        {
            Ok(SettingValue::Float(*i as f64))
        }

        (SettingKind::Float { min, max }, SettingValue::Float(_) | SettingValue::Int(_)) => {
            Err(invalid(format!("{name} must be between {min} and {max}")))
        }

        (SettingKind::Text, SettingValue::Text(t)) => {
            let t = t.trim();
            match s.check.map(|check| check(t)) {
                Some(Err(why)) => Err(invalid(format!("{name} {why}"))),
                _ => Ok(SettingValue::Text(t.to_string())),
            }
        }

        (SettingKind::Choice { options }, SettingValue::Text(t))
            if options.contains(&t.to_lowercase()) =>
        {
            Ok(SettingValue::Text(t.to_lowercase()))
        }

        (SettingKind::Choice { options }, SettingValue::Text(_)) => Err(invalid(format!(
            "{name} must be one of: {}",
            options.join(", ")
        ))),
        _ => Err(invalid(format!("{name} was given the wrong kind of value"))),
    };
}

fn to_value(v: &SettingValue) -> Value {
    return match v {
        SettingValue::Bool(b) => Value::from(*b),
        SettingValue::Int(i) => Value::from(*i),
        SettingValue::Float(f) => Value::from(*f),
        SettingValue::Text(t) => Value::from(t.as_str()),
    };
}

/// Sets `a.b` in the document, creating the tables on the way.
fn set_path(doc: &mut DocumentMut, key: &str, v: &SettingValue) -> Result<(), CommandError> {
    let parts: Vec<&str> = key.split('.').collect();
    let (last, tables) = parts.split_last().ok_or_else(|| invalid("empty key"))?;
    let mut table: &mut Table = doc.as_table_mut();
    for t in tables {
        let item = table.entry(t).or_insert(Item::Table(Table::new()));
        table = item
            .as_table_mut()
            .ok_or_else(|| invalid(format!("`{t}` in the config file is not a table")))?;
    }

    set_value(table, last, to_value(v));
    return Ok(());
}

/// Removes `a.b`, and the table `a` if that leaves it empty.
fn remove_path(doc: &mut DocumentMut, key: &str) {
    let parts: Vec<&str> = key.split('.').collect();
    if let [table, last] = parts.as_slice() {
        if let Some(t) = doc.get_mut(table).and_then(|i| i.as_table_mut()) {
            t.remove(last);
            if t.is_empty() {
                doc.remove(table);
            }
        }
    } else if let [last] = parts.as_slice() {
        doc.remove(last);
    }
}

fn has_path(doc: &DocumentMut, key: &str) -> bool {
    let mut item: &Item = doc.as_item();
    for part in key.split('.') {
        match item.get(part) {
            Some(next) => item = next,
            None => return false,
        }
    }

    return true;
}

struct Inner {
    config: Arc<Config>,
    customised: HashSet<String>,
    file: Option<PathBuf>,
    last_mtime: Option<SystemTime>,
    generation: u64,
}

/// The live configuration. Edits go to the TOML file (keeping its comments) and take effect straight
/// away where the setting allows it; changes made to the file by hand are picked up too.
#[derive(Clone)]
pub struct SettingsStore {
    inner: Arc<Mutex<Inner>>,
    changed: watch::Sender<u64>,
}

fn mtime(path: &PathBuf) -> Option<SystemTime> {
    return std::fs::metadata(path).and_then(|m| m.modified()).ok();
}

impl SettingsStore {
    pub fn new(config: &Config) -> Self {
        let (changed, _) = watch::channel(0);
        let inner = Inner {
            config: Arc::new(config.clone()),
            customised: HashSet::new(),
            file: None,
            last_mtime: None,
            generation: 0,
        };

        return Self {
            inner: Arc::new(Mutex::new(inner)),
            changed,
        };
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        return self.inner.lock().unwrap_or_else(|e| e.into_inner());
    }

    /// Edits are written to this file, and it is watched for changes made by hand. Until it is set,
    /// edits are refused (so tests never touch a real config).
    pub fn attach_file(&self, path: PathBuf) {
        let customised = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| t.parse::<DocumentMut>().ok())
            .map(|d| customised_keys(&d))
            .unwrap_or_default();
        let mut i = self.lock();
        i.customised = customised;
        i.last_mtime = mtime(&path);
        i.file = Some(path);
    }

    pub fn config(&self) -> Arc<Config> {
        return self.lock().config.clone();
    }

    /// Fires whenever the settings change, so services can re-read them.
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        return self.changed.subscribe();
    }

    pub fn infos(&self) -> Vec<SettingInfo> {
        let (config, customised) = {
            let i = self.lock();
            (i.config.clone(), i.customised.clone())
        };

        let defaults = Config::default();
        return specs()
            .into_iter()
            .map(|s| SettingInfo {
                value: (s.get)(&config),
                default: (s.get)(&defaults),
                customised: customised.contains(s.key),
                key: s.key.to_string(),
                group: s.group.to_string(),
                label: s.label.to_string(),
                description: s.description.to_string(),
                kind: s.kind,
                apply: s.apply,
                editable: s.editable,
            })
            .collect();
    }

    /// What clients derive from the settings.
    pub fn info(&self) -> DaemonInfo {
        let c = self.config();
        return DaemonInfo {
            overlay_port: c.overlay.port,
            hotkeys: c.hotkeys.clone(),
        };
    }

    fn replace(&self, config: Config, customised: HashSet<String>, mtime: Option<SystemTime>) {
        let generation = {
            let mut i = self.lock();
            i.config = Arc::new(config);
            i.customised = customised;
            i.last_mtime = mtime;
            i.generation += 1;
            i.generation
        };

        let _ = self.changed.send(generation);
    }

    fn change(&self, key: &str, new_value: Option<SettingValue>) -> Result<(), CommandError> {
        let all = specs();
        let Some(s) = all.iter().find(|s| s.key == key) else {
            return Err(CommandError::NotFound);
        };

        if !s.editable {
            return Err(invalid(format!(
                "{} can only be changed in the config file",
                s.label
            )));
        }

        let value = new_value.as_ref().map(|v| validate(s, v)).transpose()?;
        let path = self
            .lock()
            .file
            .clone()
            .ok_or_else(|| invalid("no config file is attached"))?;

        let _file = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(invalid(format!("reading the config file: {e}"))),
        };

        let mut doc: DocumentMut = text
            .parse()
            .map_err(|e| invalid(format!("the config file is not valid TOML: {e}")))?;
        match &value {
            Some(v) => set_path(&mut doc, key, v)?,
            None => remove_path(&mut doc, key),
        }

        let new_text = doc.to_string();
        let config = Config::parse(&new_text, &path).map_err(invalid)?;

        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| invalid(format!("creating the config folder: {e}")))?;
        }

        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, &new_text)
            .map_err(|e| invalid(format!("writing the config file: {e}")))?;
        std::fs::rename(&tmp, &path)
            .map_err(|e| invalid(format!("replacing the config file: {e}")))?;
        self.replace(config, customised_keys(&doc), mtime(&path));
        return Ok(());
    }

    pub fn set(&self, key: &str, value: SettingValue) -> Result<(), CommandError> {
        return self.change(key, Some(value));
    }

    pub fn reset(&self, key: &str) -> Result<(), CommandError> {
        return self.change(key, None);
    }

    /// Picks up edits made to the file by hand. A file that no longer parses is ignored with a warning.
    pub fn reload_if_changed(&self) -> bool {
        let (path, last) = {
            let i = self.lock();
            match i.file.clone() {
                Some(p) => (p, i.last_mtime),
                None => return false,
            }
        };

        let now = mtime(&path);
        if now == last {
            return false;
        }

        self.lock().last_mtime = now;
        let _file = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let parsed = text
            .parse::<DocumentMut>()
            .map_err(|e| e.to_string())
            .and_then(|d| {
                let c = Config::parse(&text, &path).map_err(|e| e.to_string())?;
                Ok((c, customised_keys(&d)))
            });

        let (config, customised) = match parsed {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("ignoring the edited config file: {e}");
                return false;
            }
        };

        if *self.config() == config && self.lock().customised == customised {
            return false;
        }

        self.replace(config, customised, now);
        tracing::info!("reloaded settings from the config file");
        return true;
    }
}

fn customised_keys(doc: &DocumentMut) -> HashSet<String> {
    return specs()
        .iter()
        .filter(|s| has_path(doc, s.key))
        .map(|s| s.key.to_string())
        .collect();
}

/// Pushes a changed configuration into the services that cache parts of it. Everything else reads
/// the live settings when it needs them.
async fn apply(rt: &Runtime, old: &Config, new: &Config) {
    let now = crate::notices::now_ms();
    if old.pomodoro != new.pomodoro {
        for e in rt.pomodoro.reconfigure(&new.pomodoro, now) {
            rt.bus.publish(e);
        }
    }

    if old.mascot.gap_secs != new.mascot.gap_secs
        || old.mascot.queue_cap != new.mascot.queue_cap
        || old.mascot.live_speech_cooldown_secs != new.mascot.live_speech_cooldown_secs
    {
        rt.mascot.reconfigure(&new.mascot);
    }

    if old.mascot.enabled != new.mascot.enabled {
        match rt.mascot.set_enabled(&rt.storage, new.mascot.enabled).await {
            Ok(events) => events.into_iter().for_each(|e| rt.bus.publish(e)),
            Err(e) => tracing::error!("applying the mascot setting: {e}"),
        }
    }

    if old.theme != new.theme {
        rt.bus.publish(Event::ThemeChanged {
            theme: new.theme.resolve(),
        });
    }

    if old.quota != new.quota {
        rt.quota.set_config(new.quota.clone());
        rt.quota.republish(now).await;
    }
}

/// Applies settings as they change and picks up hand edits to the config file.
pub fn spawn(rt: &Runtime) {
    let rt = rt.clone();
    let mut changed = rt.settings.subscribe();
    rt.clone().tasks.spawn(async move {
        let mut previous = rt.settings.config();
        let mut poll = tokio::time::interval(FILE_POLL);
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = poll.tick() => {
                    rt.settings.reload_if_changed();
                }

                _ = changed.changed() => {
                    let new = rt.settings.config();
                    apply(&rt, &previous, &new).await;
                    previous = new;
                    rt.bus.publish(Event::SettingsChanged { settings: rt.settings.infos(), info: rt.settings.info() });
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "# My Kyoshi config\n[logging]\nlevel = \"debug\"  # chatty while testing\n\n[overlay]\nport = 7878\n";

    fn store_with(text: &str) -> (SettingsStore, PathBuf, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, text).unwrap();
        let store = SettingsStore::new(&Config::parse(text, &path).unwrap());
        store.attach_file(path.clone());
        return (store, path, dir);
    }

    fn info(store: &SettingsStore, key: &str) -> SettingInfo {
        return store
            .infos()
            .into_iter()
            .find(|i| i.key == key)
            .unwrap_or_else(|| panic!("no setting {key}"));
    }

    #[test]
    fn every_setting_maps_to_a_real_config_field_and_round_trips() {
        // Config ignores unknown keys, so a typo in a key would silently do nothing. Setting each key to a
        // value that differs from the default, and reading it back, catches that.
        let (store, _path, _dir) = store_with("");
        for s in specs().into_iter().filter(|s| s.editable) {
            let default = (s.get)(&Config::default());
            let probe = match (&s.kind, &default) {
                (SettingKind::Bool, SettingValue::Bool(b)) => SettingValue::Bool(!b),
                (SettingKind::Int { min, max }, SettingValue::Int(d)) => {
                    SettingValue::Int(if d == min { min + 1 } else { *min }.min(*max))
                }

                (SettingKind::Float { min, max }, SettingValue::Float(d)) => {
                    SettingValue::Float(if (*d - min).abs() < 1e-9 {
                        (min + max) / 4.0
                    } else {
                        *min
                    })
                }

                (SettingKind::Choice { options }, SettingValue::Text(d)) => {
                    SettingValue::Text(options.iter().find(|o| *o != d).unwrap().clone())
                }

                (SettingKind::Text, _) => SettingValue::Text("probe".into()),
                other => panic!("{} has a mismatched kind and default: {other:?}", s.key),
            };

            store
                .set(s.key, probe.clone())
                .unwrap_or_else(|e| panic!("{}: {e}", s.key));
            let got = info(&store, s.key);
            assert_eq!(
                got.value, probe,
                "{} did not read back what was written",
                s.key
            );
            assert!(got.customised, "{}", s.key);
            store.reset(s.key).unwrap();
            let got = info(&store, s.key);
            assert_eq!(
                (got.value, got.customised),
                (default, false),
                "{} did not return to its default",
                s.key
            );
        }
    }

    #[test]
    fn editing_keeps_the_files_comments_and_layout() {
        let (store, path, _dir) = store_with(START);
        store
            .set("pomodoro.focus_minutes", SettingValue::Float(50.0))
            .unwrap();
        store.set("overlay.port", SettingValue::Int(9000)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# My Kyoshi config\n"), "{text}");
        assert!(
            text.contains("level = \"debug\"  # chatty while testing"),
            "{text}"
        );
        assert!(
            text.contains("[pomodoro]") && text.contains("focus_minutes = 50.0"),
            "{text}"
        );
        assert_eq!(
            text.matches("port =").count(),
            1,
            "the existing key is updated, not duplicated: {text}"
        );
        assert_eq!(store.config().overlay.port, 9000);

        store.reset("pomodoro.focus_minutes").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("pomodoro"),
            "an emptied table goes too: {text}"
        );
        assert!(text.contains("# My Kyoshi config"));
    }

    #[test]
    fn a_comment_on_an_edited_line_survives() {
        let (store, path, _dir) = store_with("[overlay]\nport = 7878   # OBS uses this\n");
        store.set("overlay.port", SettingValue::Int(9000)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("port = 9000   # OBS uses this"), "{text}");
    }

    #[test]
    fn invalid_values_are_refused_and_the_file_is_left_alone() {
        let (store, path, _dir) = store_with(START);
        let bad =
            |k: &str, v: SettingValue| matches!(store.set(k, v), Err(CommandError::Invalid { .. }));
        assert!(
            bad("overlay.port", SettingValue::Int(80)),
            "below the allowed range"
        );
        assert!(
            bad("overlay.port", SettingValue::Text("x".into())),
            "wrong kind"
        );
        assert!(
            bad("logging.level", SettingValue::Text("loud".into())),
            "not one of the options"
        );
        assert!(bad("pomodoro.auto_start_next", SettingValue::Int(1)));
        assert!(bad("pomodoro.focus_minutes", SettingValue::Float(f64::NAN)));
        assert!(
            bad("data_dir", SettingValue::Text("/elsewhere".into())),
            "read-only"
        );
        assert_eq!(
            store.set("nope.nope", SettingValue::Bool(true)),
            Err(CommandError::NotFound)
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), START);
        // Whole numbers are fine for float settings; choices are case-insensitive.
        store
            .set("pomodoro.focus_minutes", SettingValue::Int(30))
            .unwrap();
        store
            .set("logging.level", SettingValue::Text("WARN".into()))
            .unwrap();
        assert_eq!(store.config().logging.level, "warn");
    }

    #[test]
    fn settings_report_defaults_customisation_and_when_they_apply() {
        let (store, _path, _dir) = store_with(START);
        let level = info(&store, "logging.level");
        assert_eq!(
            (level.value.clone(), level.default.clone(), level.customised),
            (
                SettingValue::Text("debug".into()),
                SettingValue::Text("info".into()),
                true
            )
        );
        assert_eq!(level.apply, SettingApply::Restart);
        let focus = info(&store, "pomodoro.focus_minutes");
        assert_eq!(
            (focus.value, focus.customised, focus.apply),
            (SettingValue::Float(25.0), false, SettingApply::Live)
        );
        assert!(!info(&store, "data_dir").editable);
        let keys: Vec<_> = store.infos().into_iter().map(|i| i.key).collect();
        assert_eq!(
            keys.len(),
            keys.iter().collect::<HashSet<_>>().len(),
            "keys are unique"
        );
    }

    #[test]
    fn edits_without_a_file_or_to_a_broken_one_are_refused() {
        let store = SettingsStore::new(&Config::default());
        assert!(matches!(
            store.set("overlay.port", SettingValue::Int(9000)),
            Err(CommandError::Invalid { .. })
        ));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "this is = not [valid toml").unwrap();
        let store = SettingsStore::new(&Config::default());
        store.attach_file(path.clone());
        assert!(matches!(
            store.set("overlay.port", SettingValue::Int(9000)),
            Err(CommandError::Invalid { .. })
        ));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "this is = not [valid toml"
        );
    }

    #[test]
    fn a_missing_file_is_created_and_changes_notify_subscribers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/config.toml");
        let store = SettingsStore::new(&Config::default());
        store.attach_file(path.clone());
        let rx = store.subscribe();
        assert!(!rx.has_changed().unwrap());
        store.set("obs.enabled", SettingValue::Bool(true)).unwrap();
        assert!(rx.has_changed().unwrap());
        assert!(Config::load(&path).unwrap().obs.enabled);
    }

    #[test]
    fn hand_edits_are_picked_up_but_broken_ones_and_our_own_writes_are_not() {
        let (store, path, _dir) = store_with(START);
        assert!(!store.reload_if_changed());
        store.set("overlay.port", SettingValue::Int(9000)).unwrap();
        assert!(
            !store.reload_if_changed(),
            "our own write is not a hand edit"
        );

        std::thread::sleep(Duration::from_millis(20));
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{text}\n[mascot]\ngap_secs = 5.0\n")).unwrap();
        assert!(store.reload_if_changed());
        assert_eq!(store.config().mascot.gap_secs, 5.0);
        assert!(info(&store, "mascot.gap_secs").customised);

        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&path, "this is = not [valid toml").unwrap();
        assert!(!store.reload_if_changed());
        assert_eq!(
            store.config().mascot.gap_secs,
            5.0,
            "the running settings survive a broken file"
        );
    }

    #[test]
    fn theme_settings_are_checked_and_resolve_for_the_overlays() {
        let (store, _path, _dir) = store_with("");
        store
            .set("theme.preset", SettingValue::Text("Light".into()))
            .unwrap();
        store
            .set("theme.accent", SettingValue::Text("rgb(0 170 136)".into()))
            .unwrap();
        let t = store.config().theme.resolve();
        assert_eq!(
            (t.text_color.as_str(), t.accent.as_str()),
            ("#111111", "rgb(0 170 136)")
        );
        let shown = store
            .infos()
            .into_iter()
            .find(|i| i.key == "theme.accent")
            .unwrap();
        assert_eq!(shown.value, SettingValue::Text("rgb(0 170 136)".into()));
        for bad in [
            "red; } body { display:none",
            "url(http://evil)",
            "",
            "<script>",
        ] {
            assert!(
                store
                    .set("theme.accent", SettingValue::Text(bad.into()))
                    .is_err(),
                "{bad:?} must be refused"
            );
        }

        assert!(
            store
                .set("theme.preset", SettingValue::Text("neon".into()))
                .is_err()
        );
        assert!(
            store
                .set("theme.font_scale_percent", SettingValue::Int(500))
                .is_err()
        );
    }

    #[test]
    fn daemon_info_follows_the_settings() {
        let (store, _path, _dir) = store_with("");
        assert_eq!(store.info().overlay_port, 7878);
        store.set("overlay.port", SettingValue::Int(9001)).unwrap();
        store
            .set(
                "hotkeys.tick_task",
                SettingValue::Text("cmd+shift+t".into()),
            )
            .unwrap();
        let info = store.info();
        assert_eq!(
            (info.overlay_port, info.hotkeys.tick_task.as_str()),
            (9001, "cmd+shift+t")
        );
    }
}
