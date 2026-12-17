mod launch;
mod paths;
mod profile;
mod settings;
mod vault;

use anyhow::{bail, Result};

const USAGE: &str = "\
switch - run Claude Code against a chosen API provider

Usage:
  switch [claude args]               start claude with the default profile
  switch <name> [claude args]        start claude with profile <name>, e.g. switch ppapi -c
  switch list                        list profiles (* = default)
  switch add <name> <base-url> [--model <model>]
                                     create a profile; the API key is typed at a hidden prompt
  switch default <name>              make <name> the default (written into Claude Code's settings.json)
  switch rm <name> [-y]              delete a profile
  switch key                         print the active profile's key (Claude Code's apiKeyHelper runs this)

Profiles live in $CLAUDE_CONFIG_DIR/switch (default ~/.claude/switch). Keys are encrypted with
~/.config/vault/master.key ($SWITCH_VAULT_KEY) in the format of `openssl enc -aes-256-cbc -pbkdf2`.
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(err) = run(&args) {
        eprintln!("switch: {err:#}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<()> {
    let Some(first) = args.first().map(String::as_str) else {
        return launch::claude(&[]);
    };
    match first {
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            Ok(())
        }
        "-V" | "--version" => {
            println!("switch {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "list" => profile::list(),
        "add" => add(&args[1..]),
        "default" => match args.get(1) {
            Some(name) => settings::set_default(name),
            None => bail!("usage: switch default <name>"),
        },
        "rm" => match args.get(1) {
            Some(name) => profile::remove(name, args[2..].iter().any(|a| a == "-y")),
            None => bail!("usage: switch rm <name> [-y]"),
        },
        "key" => vault::print_key(),
        _ if first.starts_with('-') => launch::claude(args),
        name => {
            let profile_file = profile::existing_path(name)?;
            let mut claude_args = vec![
                "--settings".to_string(),
                profile_file.to_string_lossy().into_owned(),
            ];
            claude_args.extend_from_slice(&args[1..]);
            launch::claude(&claude_args)
        }
    }
}

fn add(args: &[String]) -> Result<()> {
    let mut positional = Vec::new();
    let mut model = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--model" {
            model = Some(
                iter.next()
                    .ok_or_else(|| anyhow::anyhow!("--model needs a value"))?
                    .clone(),
            );
        } else if let Some(value) = arg.strip_prefix("--model=") {
            model = Some(value.to_string());
        } else {
            positional.push(arg.clone());
        }
    }
    match positional.as_slice() {
        [name, base_url] => profile::add(name, base_url, model.as_deref()),
        _ => bail!("usage: switch add <name> <base-url> [--model <model>]"),
    }
}
