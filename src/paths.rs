use std::path::PathBuf;

use anyhow::{Context, Result};

pub fn home() -> Result<PathBuf> {
    home::home_dir().context("cannot determine the home directory")
}

/// Claude Code honours CLAUDE_CONFIG_DIR, so profiles follow the settings they override.
pub fn claude_config_dir() -> Result<PathBuf> {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(dir) if !dir.is_empty() => Ok(PathBuf::from(dir)),
        _ => Ok(home()?.join(".claude")),
    }
}

pub fn settings_file() -> Result<PathBuf> {
    Ok(claude_config_dir()?.join("settings.json"))
}

pub fn profiles_dir() -> Result<PathBuf> {
    Ok(claude_config_dir()?.join("switch"))
}

pub fn vault_key_file() -> Result<PathBuf> {
    match std::env::var_os("SWITCH_VAULT_KEY") {
        Some(path) if !path.is_empty() => Ok(PathBuf::from(path)),
        _ => Ok(home()?.join(".config").join("vault").join("master.key")),
    }
}
