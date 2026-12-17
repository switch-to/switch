use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

/// Starts claude with the given arguments, replacing this process where the platform allows it.
pub fn claude(args: &[String]) -> Result<()> {
    let program = which::which("claude").context("claude was not found on PATH")?;
    let mut command = Command::new(&program);
    command.args(args);
    // A key exported in the calling shell would win over the profile's apiKeyHelper.
    for var in [
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_BASE_URL",
    ] {
        command.env_remove(var);
    }
    run(command, &program)
}

#[cfg(unix)]
fn run(mut command: Command, program: &Path) -> Result<()> {
    use std::os::unix::process::CommandExt;
    let err = command.exec();
    Err(err).with_context(|| format!("cannot start {}", program.display()))
}

#[cfg(windows)]
fn run(mut command: Command, program: &Path) -> Result<()> {
    // Ctrl-C reaches both processes; claude handles it and the launcher only waits for it to exit.
    let _ = ctrlc::set_handler(|| {});
    let status = command
        .status()
        .with_context(|| format!("cannot start {}", program.display()))?;
    std::process::exit(status.code().unwrap_or(1));
}
