use std::path::PathBuf;

/// `~/Library/Application Support/Kyoshi`.
pub fn app_support_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    return home.join("Library/Application Support/Kyoshi");
}

/// Where the app sends kyoshid's output when it starts it. `KYOSHI_DAEMON_LOG` overrides the default.
pub fn daemon_log_path() -> PathBuf {
    if let Some(p) = std::env::var_os("KYOSHI_DAEMON_LOG") {
        return PathBuf::from(p);
    }

    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    return home.join("Library/Logs/Kyoshi/kyoshid.log");
}

/// The daemon's Unix socket. `KYOSHI_SOCKET` overrides the default.
pub fn socket_path() -> PathBuf {
    if let Some(p) = std::env::var_os("KYOSHI_SOCKET") {
        return PathBuf::from(p);
    }

    return app_support_dir().join("kyoshid.sock");
}
