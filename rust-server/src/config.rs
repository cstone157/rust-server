use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub media: MediaConfig,
    pub auth: AuthConfig,
    pub logging: LoggingConfig,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub frontend_path: Option<PathBuf>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MediaConfig {
    pub scan_directories: Vec<PathBuf>,
    #[serde(default = "default_rescan_interval")]
    pub rescan_interval_minutes: u64,
}

fn default_rescan_interval() -> u64 {
    0
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthConfig {
    #[serde(default = "default_jwt_expiry")]
    pub jwt_expiry_hours: u64,
    #[serde(default = "default_refresh_expiry")]
    pub refresh_expiry_hours: u64,
}

fn default_jwt_expiry() -> u64 {
    24
}

fn default_refresh_expiry() -> u64 {
    168
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LoggingConfig {
    #[serde(default = "default_log_level")]
    pub level: String,
}

fn default_log_level() -> String {
    "info".to_string()
}

impl Config {
    pub fn load(config_path: &Path) -> Result<Self, anyhow::Error> {
        let contents = std::fs::read_to_string(config_path)?;
        let config: Self = toml::from_str(&contents)?;
        Ok(config)
    }

    pub fn default_config() -> Self {
        Self {
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 8080,
                frontend_path: None,
            },
            media: MediaConfig {
                scan_directories: vec![],
                rescan_interval_minutes: 0,
            },
            auth: AuthConfig {
                jwt_expiry_hours: 24,
                refresh_expiry_hours: 168,
            },
            logging: LoggingConfig {
                level: "info".to_string(),
            },
        }
    }
}
