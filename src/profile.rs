use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{json, Map, Value};

use crate::{paths, settings, vault};

pub const BASE_URL: &str = "ANTHROPIC_BASE_URL";
pub const TOKEN_ENC: &str = "SWITCH_TOKEN_ENC";
pub const PROFILE: &str = "SWITCH_PROFILE";

pub fn path(name: &str) -> Result<PathBuf> {
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if !valid {
        bail!("profile name must consist of letters, digits, '-', '_' or '.'");
    }
    Ok(paths::profiles_dir()?.join(format!("{name}.json")))
}

pub fn existing_path(name: &str) -> Result<PathBuf> {
    let file = path(name)?;
    if !file.is_file() {
        bail!("no profile '{name}'; see `switch list`");
    }
    Ok(file)
}

pub fn load(file: &Path) -> Result<Value> {
    let bytes = fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("{} is not valid JSON", file.display()))
}

pub fn add(name: &str, base_url: &str, model: Option<&str>) -> Result<()> {
    if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
        bail!("base-url must start with http:// or https://");
    }
    let file = path(name)?;
    if file.exists() {
        bail!("profile '{name}' exists; run `switch rm {name}` first");
    }
    let key = read_key(name)?;
    let key = key.trim();
    if key.is_empty() {
        bail!("empty key");
    }
    let mut env = Map::new();
    env.insert(BASE_URL.to_string(), json!(base_url.trim_end_matches('/')));
    env.insert(
        TOKEN_ENC.to_string(),
        json!(vault::encrypt_with_vault(key)?),
    );
    env.insert(PROFILE.to_string(), json!(name));
    let mut profile = Map::new();
    profile.insert("env".to_string(), Value::Object(env));
    if let Some(model) = model {
        profile.insert("model".to_string(), json!(model));
    }
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    write_private(&file, &Value::Object(profile))?;
    println!(
        "profile {name} written to {}; start it with: switch {name}",
        file.display()
    );
    Ok(())
}

/// Interactive use gets a hidden prompt; a pipe (`cat key | switch add ...`) is read as one line.
fn read_key(name: &str) -> Result<String> {
    if io::stdin().is_terminal() {
        return rpassword::prompt_password(format!("API key for {name} (hidden): "))
            .context("reading the key");
    }
    let mut key = String::new();
    io::stdin()
        .read_line(&mut key)
        .context("reading the key from stdin")?;
    Ok(key)
}

pub fn write_private(file: &Path, value: &Value) -> Result<()> {
    let text = serde_json::to_string_pretty(value)? + "\n";
    fs::write(file, text).with_context(|| format!("cannot write {}", file.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(file, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn list() -> Result<()> {
    let dir = paths::profiles_dir()?;
    let mut files: Vec<PathBuf> = match fs::read_dir(&dir) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|file| file.extension().is_some_and(|ext| ext == "json"))
            .collect(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(err) => return Err(err).with_context(|| format!("cannot read {}", dir.display())),
    };
    files.sort();
    if files.is_empty() {
        println!("no profiles yet; run: switch add <name> <base-url>");
        return Ok(());
    }
    let current = settings::current_profile()?;
    for file in files {
        let name = file
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let profile = load(&file)?;
        let base_url = profile["env"][BASE_URL].as_str().unwrap_or("?");
        let model = profile["model"].as_str().unwrap_or("");
        let mark = if current.as_deref() == Some(name.as_str()) {
            "*"
        } else {
            " "
        };
        println!("{mark} {name:<12} {base_url:<32} {model}");
    }
    Ok(())
}

pub fn remove(name: &str, yes: bool) -> Result<()> {
    let file = existing_path(name)?;
    if !yes {
        print!("delete profile '{name}'? [y/N] ");
        io::stdout().flush()?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer)?;
        if !matches!(answer.trim(), "y" | "Y" | "yes") {
            println!("kept");
            return Ok(());
        }
    }
    fs::remove_file(&file).with_context(|| format!("cannot delete {}", file.display()))?;
    println!("profile {name} deleted");
    Ok(())
}
