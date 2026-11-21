use serde::Deserialize;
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
    pub data_dir: PathBuf,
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

impl Default for Config {
    fn default() -> Self {
        return Self { logging: LoggingConfig::default(), overlay: OverlayConfig::default(), data_dir: default_dir("data") };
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

fn app_support() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    return home.join("Library/Application Support/Kyoshi");
}

fn default_dir(name: &str) -> PathBuf {
    return app_support().join(name);
}

/// `KYOSHI_CONFIG` overrides the default location.
pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("KYOSHI_CONFIG") {
        return PathBuf::from(p);
    }
    return app_support().join("config.toml");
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
    fn missing_file_is_defaults_and_bad_toml_errors() {
        assert_eq!(Config::load(Path::new("/nonexistent/kyoshi.toml")).unwrap(), Config::default());
        assert!(matches!(Config::parse("overlay = 3", Path::new("c")), Err(ConfigError::Parse { .. })));
    }
}
