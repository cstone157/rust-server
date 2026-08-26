use serde::Deserialize;
use std::{env, fs, path::PathBuf};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("failed to read config file: {0}")]
    Io(#[from] std::io::Error),

    #[error("failed to parse config TOML: {0}")]
    Parse(#[from] toml::de::Error),
}

/// Server listening configuration.
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub frontend_path: Option<PathBuf>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 8080,
            frontend_path: None,
        }
    }
}

/// Media scanning configuration.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct MediaConfig {
    pub scan_directories: Vec<PathBuf>,
    #[serde(default = "default_rescan_interval")]
    pub rescan_interval_minutes: i64,
}

fn default_rescan_interval() -> i64 {
    0
}

impl Default for MediaConfig {
    fn default() -> Self {
        Self {
            scan_directories: Vec::new(),
            rescan_interval_minutes: default_rescan_interval(),
        }
    }
}

/// Authentication configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct AuthConfig {
    #[serde(default = "default_jwt_expiry")]
    pub jwt_expiry_hours: u64,
}

fn default_jwt_expiry() -> u64 {
    24
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            jwt_expiry_hours: default_jwt_expiry(),
        }
    }
}

/// Logging configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct LoggingConfig {
    #[serde(default = "default_log_level")]
    pub level: String,
}

fn default_log_level() -> String {
    "info".to_string()
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
        }
    }
}

/// Application-wide configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub media: MediaConfig,
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default)]
    pub logging: LoggingConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            media: MediaConfig::default(),
            auth: AuthConfig::default(),
            logging: LoggingConfig::default(),
        }
    }
}

impl Config {
    /// Load configuration, searching standard locations and falling back to defaults.
    ///
    /// Search order:
    /// 1. Path from `RUST_SERVER_CONFIG` env var
    /// 2. `~/.config/rust-server/config.toml`
    /// 3. `./config/config.toml` (relative to current dir)
    /// 4. Compiled-in default values
    pub fn load() -> Result<Self, ConfigError> {
        let mut config = Self::default();

        // Candidates in priority order
        let candidates = Self::search_paths();

        for candidate in &candidates {
            if candidate.exists() {
                tracing::info!(path = ?candidate, "Loading config file");
                let contents = fs::read_to_string(candidate)?;
                let file_config: Config = toml::from_str(&contents)?;

                // Merge: non-default values from file override defaults
                if !file_config.media.scan_directories.is_empty() {
                    config.media = file_config.media;
                } else {
                    // Preserve default scan directories if not set
                    let mut scan_dirs = Vec::new();
                    for dir in &["/home", "/media", "/mnt"] {
                        let p = PathBuf::from(dir).join("user").join("Music");
                        if p.exists() {
                            scan_dirs.push(p);
                        }
                    }
                    config.media.scan_directories = scan_dirs;
                }

                return Ok(config);
            }
        }

        // No config file found — apply defaults and warn about scan directories
        tracing::warn!("No config file found, using defaults");
        let mut scan_dirs = Vec::new();
        for dir in &["/home", "/media", "/mnt"] {
            let p = PathBuf::from(dir).join("user").join("Music");
            if p.exists() {
                scan_dirs.push(p);
            }
        }
        config.media.scan_directories = scan_dirs;

        Ok(config)
    }

    fn search_paths() -> Vec<PathBuf> {
        let mut paths = Vec::new();

        // 1. Environment variable
        if let Ok(env_path) = env::var("RUST_SERVER_CONFIG") {
            paths.push(PathBuf::from(env_path));
        }

        // 2. XDG config directory: ~/.config/rust-server/config.toml
        if let Some(home) = env::var_os("HOME") {
            paths.push(PathBuf::from(home).join(".config").join("rust-server").join("config.toml"));
        }

        // 3. Relative to current working directory
        paths.push(PathBuf::from("./config/config.toml"));

        paths
    }

    /// Format a human-readable summary of the configuration.
    pub fn fmt_summary(&self) -> String {
        let frontend = self.server.frontend_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "none".to_string());
        
        format!(
            "Server: {}:{}, Frontend: {}, Auth JWT: {}h, Scan dirs: {}, Rescan: {:?}m, Logging: {}",
            self.server.host,
            self.server.port,
            frontend,
            self.auth.jwt_expiry_hours,
            self.media.scan_directories.len(),
            if self.media.rescan_interval_minutes == -1 { -1 } else { self.media.rescan_interval_minutes },
            self.logging.level,
        )
    }
}
