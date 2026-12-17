use std::fs;
use std::io;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde_json::{Map, Value};

use crate::{paths, profile};

/// What Claude Code runs to obtain the API key; it resolves to this binary on PATH.
pub const API_KEY_HELPER: &str = "switch key";

fn load(file: &Path) -> Result<Map<String, Value>> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(err) => return Err(err).with_context(|| format!("cannot read {}", file.display())),
    };
    match serde_json::from_slice(&bytes)
        .with_context(|| format!("{} is not valid JSON", file.display()))?
    {
        Value::Object(map) => Ok(map),
        _ => bail!("{} is not a JSON object", file.display()),
    }
}

pub fn current_profile() -> Result<Option<String>> {
    let settings = load(&paths::settings_file()?)?;
    Ok(settings
        .get("env")
        .and_then(|env| env.get(profile::PROFILE))
        .and_then(Value::as_str)
        .map(str::to_string))
}

pub fn set_default(name: &str) -> Result<()> {
    let chosen = profile::load(&profile::existing_path(name)?)?;
    let chosen_env = chosen["env"]
        .as_object()
        .context("profile has no \"env\" object")?;
    let settings_file = paths::settings_file()?;
    let mut settings = load(&settings_file)?;
    apply(&mut settings, chosen_env, chosen.get("model"))?;
    write(&settings_file, &settings)?;
    println!("default profile is now {name}; takes effect on the next claude start");
    Ok(())
}

fn apply(
    settings: &mut Map<String, Value>,
    chosen_env: &Map<String, Value>,
    model: Option<&Value>,
) -> Result<()> {
    let env = settings
        .entry("env")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .context("settings.json: \"env\" is not an object")?;
    for (key, value) in chosen_env {
        env.insert(key.clone(), value.clone());
    }
    if let Some(model) = model {
        settings.insert("model".to_string(), model.clone());
    }
    settings.insert(
        "apiKeyHelper".to_string(),
        Value::String(API_KEY_HELPER.to_string()),
    );
    Ok(())
}

/// Written through a temp file: settings.json is Claude Code's live config and must never end up truncated.
fn write(file: &Path, settings: &Map<String, Value>) -> Result<()> {
    let text = serde_json::to_string_pretty(&Value::Object(settings.clone()))? + "\n";
    let dir = file
        .parent()
        .context("settings.json has no parent directory")?;
    fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let temp = dir.join(".settings.json.switch-tmp");
    fs::write(&temp, text).with_context(|| format!("cannot write {}", temp.display()))?;
    fs::rename(&temp, file).with_context(|| format!("cannot replace {}", file.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn apply_merges_env_sets_model_and_helper_keeping_other_keys() {
        let mut settings = serde_json::from_value::<Map<String, Value>>(json!({
            "env": {"OTHER_ENC": "keep", "ANTHROPIC_BASE_URL": "https://old.example"},
            "hooks": {"x": 1},
            "model": "old-model"
        }))
        .unwrap();
        let chosen_env = serde_json::from_value::<Map<String, Value>>(json!({
            "ANTHROPIC_BASE_URL": "https://new.example",
            "SWITCH_TOKEN_ENC": "U2FsdGVkX1...",
            "SWITCH_PROFILE": "new"
        }))
        .unwrap();
        apply(&mut settings, &chosen_env, Some(&json!("new-model"))).unwrap();
        assert_eq!(settings["env"]["OTHER_ENC"], "keep");
        assert_eq!(settings["env"]["ANTHROPIC_BASE_URL"], "https://new.example");
        assert_eq!(settings["env"]["SWITCH_PROFILE"], "new");
        assert_eq!(settings["model"], "new-model");
        assert_eq!(settings["apiKeyHelper"], API_KEY_HELPER);
        assert_eq!(settings["hooks"]["x"], 1);
        assert_eq!(settings.keys().next().map(String::as_str), Some("env"));
    }

    #[test]
    fn apply_without_model_leaves_the_current_model_alone() {
        let mut settings =
            serde_json::from_value::<Map<String, Value>>(json!({"model": "keep"})).unwrap();
        let chosen_env = Map::new();
        apply(&mut settings, &chosen_env, None).unwrap();
        assert_eq!(settings["model"], "keep");
        assert!(settings["env"].is_object());
    }

    #[test]
    fn write_replaces_the_file_atomically_and_ends_with_newline() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let settings = serde_json::from_value::<Map<String, Value>>(json!({"a": 1})).unwrap();
        write(&file, &settings).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "{\n  \"a\": 1\n}\n");
        assert!(!dir.path().join(".settings.json.switch-tmp").exists());
    }
}
