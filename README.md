# switch

Run Claude Code against whichever API provider you choose, without typing `export ANTHROPIC_...` first.
Each provider is a profile; its API key is stored encrypted and decrypted only when Claude Code asks for it.

```
switch                       start claude with the default profile
switch ppapi -c              start claude with profile "ppapi", continuing the last conversation
switch list                  list profiles (* = default)
switch add ppapi https://ppapi.example --model claude-opus-5-5
switch default ppapi         make it the default for plain `claude` and `switch`
switch rm ppapi
```

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/switch-to/switch/main/install.sh | sh   # Linux
cargo install switch2                                                                # any platform
```

Windows binaries are on the [releases page](https://github.com/switch-to/switch/releases).
In PowerShell `switch` is a keyword, so call `switch.exe` there; Git Bash and WSL are fine.

## How it works

A profile is a Claude Code settings fragment in `~/.claude/switch/<name>.json`:

```json
{
  "env": {
    "ANTHROPIC_BASE_URL": "https://ppapi.example",
    "SWITCH_TOKEN_ENC": "U2FsdGVkX1...",
    "SWITCH_PROFILE": "ppapi"
  },
  "model": "claude-opus-5-5"
}
```

- `switch <name>` runs `claude --settings <profile>`, so the profile overrides whatever `settings.json` says.
- `switch default <name>` copies the profile's `env` (and `model`, if set) into `~/.claude/settings.json`
  and sets `"apiKeyHelper": "switch key"`.
- `switch key` is what Claude Code runs to get the API key: it decrypts `SWITCH_TOKEN_ENC` from the environment.
- Keys are encrypted with the first line of `~/.config/vault/master.key` (override with `SWITCH_VAULT_KEY`)
  in the exact format of `openssl enc -aes-256-cbc -pbkdf2 -base64`, so `openssl` can read and write them too.
- `CLAUDE_CONFIG_DIR` is honoured for both the profiles directory and `settings.json`.
- Before starting claude, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL` are removed
  from the environment, otherwise a value exported in the shell would silently win over the profile.

A profile needs no key when you only want to point at another endpoint that uses your Claude login;
just leave `switch add` out and write the JSON by hand without `SWITCH_TOKEN_ENC`.

## License

MIT
