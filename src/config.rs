use anyhow::{Context, Result};
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub default_server: String,
    pub default_host: String,
    pub auto_open: bool,
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderConfig>,
    #[serde(default)]
    pub settings: BTreeMap<String, Value>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            default_server: "http://127.0.0.1:6767".to_string(),
            default_host: "local".to_string(),
            auto_open: false,
            providers: BTreeMap::new(),
            settings: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub family: String,
    pub source: String,
    pub model: Option<String>,
    pub base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonRecord {
    pub pid: u32,
    pub url: String,
    pub data_dir: PathBuf,
}

pub fn home_dir() -> PathBuf {
    if let Ok(path) = std::env::var("OMNIGENT_HOME") {
        return PathBuf::from(path);
    }
    BaseDirs::new()
        .map(|dirs| dirs.home_dir().join(".omnigent-rs"))
        .unwrap_or_else(|| PathBuf::from(".omnigent-rs"))
}

pub fn config_path() -> PathBuf {
    home_dir().join("config.yaml")
}

pub fn store_path() -> PathBuf {
    home_dir().join("state.json")
}

pub fn store_dir() -> PathBuf {
    home_dir().join("state")
}

pub fn daemon_path() -> PathBuf {
    home_dir().join("daemon.json")
}

pub fn ensure_home() -> Result<PathBuf> {
    let dir = home_dir();
    fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    Ok(dir)
}

pub fn load_config() -> Result<AppConfig> {
    let path = config_path();
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display()))?;
    serde_yaml::from_str(&text).with_context(|| format!("invalid config {}", path.display()))
}

pub fn save_config(config: &AppConfig) -> Result<()> {
    ensure_home()?;
    let path = config_path();
    let text = serde_yaml::to_string(config)?;
    fs::write(&path, text).with_context(|| format!("failed to write {}", path.display()))
}

pub fn save_daemon(record: &DaemonRecord) -> Result<()> {
    ensure_home()?;
    let path = daemon_path();
    fs::write(&path, serde_json::to_vec_pretty(record)?)
        .with_context(|| format!("failed to write {}", path.display()))
}

pub fn load_daemon() -> Result<Option<DaemonRecord>> {
    let path = daemon_path();
    if !path.exists() {
        return Ok(None);
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display()))?;
    let record = serde_json::from_str(&text)
        .with_context(|| format!("invalid daemon record {}", path.display()))?;
    Ok(Some(record))
}

pub fn clear_daemon() -> Result<()> {
    let path = daemon_path();
    if path.exists() {
        fs::remove_file(&path).with_context(|| format!("failed to remove {}", path.display()))?;
    }
    Ok(())
}

pub fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
