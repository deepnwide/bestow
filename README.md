<div align="center">

# bestow

**Let your AI agent use secrets without ever seeing them.**

You type the secret once in a popup. It goes straight down a pipe to the command that needs it.<br>
Not into the chat. Not into a file. Not into the model's context.

[![CI](https://github.com/deepnwide/bestow/actions/workflows/ci.yml/badge.svg)](https://github.com/deepnwide/bestow/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)

English · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

<img src="docs/img/popup.png" width="520" alt="bestow popup: an agent is asking for a secret, showing the exact command that will receive it">

</div>

---

## Why

Coding agents (Claude Code, Codex, …) keep needing tokens and passwords. The usual workarounds all leak:

| What people do | Where the secret ends up |
|---|---|
| Paste the key into the chat | The model's context, the transcript, logs |
| "The key is in `~/secrets.txt`" | The agent runs `cat` and it is in the context anyway |
| `export API_KEY=…` | Shell history, `env`, the agent's context |

`bestow` closes that gap with one rule: **the agent gets a pipe, never the value.**

## How it works

```bash
bestow github-token | gh auth login --with-token
```

```mermaid
sequenceDiagram
    participant A as AI agent
    participant B as bestow
    participant U as You (popup)
    participant C as gh auth login
    A->>B: bestow github-token | gh …
    B->>B: stdout is a pipe? read the full command line
    B->>U: "An agent is asking for a secret" + exact command
    U-->>B: types the token (masked)
    B->>C: token via the pipe only
    C-->>A: "Logged in" (no token)
```

1. `bestow` refuses to run unless its stdout is a **pipe**. Run alone, an agent's output is captured to a file, so the value would land in the context. That is refused.
2. It reads the parent shell's command line and shows **the whole pipeline** in the popup, so you see exactly who receives the secret.
3. You type the value into a masked field. It is written to the pipe and never printed.

### Risky commands get a warning first

If the value would end up visible, for example piped into `cat`, `tee`, `base64`, or captured with `$(…)`, a warning appears **before** the input box. The default button is **Deny**.

<img src="docs/img/popup-warning.png" width="300" alt="Warning: the receiving command 'cat' can print the value">

### sudo, git and ssh passwords: `bestow-askpass`

`sudo`, `git` and `ssh` ask on the terminal, not stdin. They all support an *askpass* program. Point them at `bestow-askpass`:

```bash
SUDO_ASKPASS="$(command -v bestow-askpass)" sudo -A brew services restart postgresql
GIT_ASKPASS="$(command -v bestow-askpass)" git push
SSH_ASKPASS="$(command -v bestow-askpass)" SSH_ASKPASS_REQUIRE=force ssh host uptime
```

<img src="docs/img/askpass-sudo.png" width="520" alt="bestow-askpass popup for sudo, showing the command">

- Your password goes only to `sudo` / `git` / `ssh`.
- If git asks for a username and a password, you get two popups. The username field is not masked.
- Run directly from a shell, `bestow-askpass` refuses. Called by a program other than sudo/ssh/git, it shows a warning first.

## Install

### Fastest: let your agent do it

Paste this into Claude Code, Codex, Gemini CLI or any other coding agent:

```text
Install bestow by following https://raw.githubusercontent.com/deepnwide/bestow/main/INSTALL.md
```

The agent checks for Rust, installs the binaries, puts the skill in its own skills folder, and runs a test popup with you. See [the steps it follows](INSTALL.md).

### Manual install

> **Requirements:** macOS, Rust 1.85+ (`brew install rustup && rustup default stable`).

**1. Install the binaries**

```bash
cargo install --git https://github.com/deepnwide/bestow --locked
command -v bestow bestow-askpass   # both should be found (in ~/.cargo/bin)
```

**2. Teach your agent (skill)**

The skill tells the agent when and how to use `bestow`. Only its short description is loaded until it is needed. Pick the line for your agent:

```bash
# Claude Code
mkdir -p ~/.claude/skills/bestow && curl -fsSL https://raw.githubusercontent.com/deepnwide/bestow/main/skills/bestow/SKILL.md -o ~/.claude/skills/bestow/SKILL.md

# Codex, Gemini CLI, Antigravity, GitHub Copilot, OpenCode, Cursor, Windsurf, Amp
mkdir -p ~/.agents/skills/bestow && curl -fsSL https://raw.githubusercontent.com/deepnwide/bestow/main/skills/bestow/SKILL.md -o ~/.agents/skills/bestow/SKILL.md
```

<details>
<summary>Skill folders per agent (from each vendor's docs)</summary>

| Agent | User-level | Project-level |
|---|---|---|
| Claude Code | `~/.claude/skills/` | `.claude/skills/` |
| OpenAI Codex | `~/.agents/skills/` | `.agents/skills/` |
| Gemini CLI | `~/.gemini/skills/` or `~/.agents/skills/` | `.gemini/skills/` or `.agents/skills/` |
| Antigravity | `~/.gemini/config/skills/` or `~/.agents/skills/` | `.agents/skills/` |
| GitHub Copilot | `~/.copilot/skills/` or `~/.agents/skills/` | `.github/skills/`, `.agents/skills/` |
| OpenCode | `~/.config/opencode/skills/` or `~/.agents/skills/` | `.opencode/skills/`, `.agents/skills/` |
| Cursor | `~/.cursor/skills/` or `~/.agents/skills/` | `.cursor/skills/`, `.agents/skills/` |
| Windsurf | `~/.agents/skills/` | `.agents/skills/` |
| Amp | `~/.config/amp/skills/` or `~/.agents/skills/` | `.agents/skills/` |

</details>

Any other agent: paste [`skills/bestow/SKILL.md`](skills/bestow/SKILL.md) into its instructions file (for example `AGENTS.md`).

**3. Try it**

```bash
bestow demo | wc -c
```

Type anything in the popup. You see only the character count.

## Usage

| Consumer reads the secret from | Pattern |
|---|---|
| stdin | `bestow <id> \| <command> --password-stdin` |
| a file path | `<command> --password-file <(bestow <id>)` |
| a terminal prompt (sudo, git, ssh) | `SUDO_ASKPASS=… sudo -A …` (see above) |

Options:

| Option | Meaning |
|---|---|
| `--newline` | Append `\n` (for consumers that read a line) |
| `BESTOW_LANG=en\|ko\|ja\|zh` | Force the popup language (default: your macOS language) |

Typical one-time setups that read from stdin:

```bash
bestow github-token | gh auth login --with-token
bestow ghcr-token   | docker login ghcr.io -u USER --password-stdin
```

### Providers: answer from somewhere else

By default the value is typed in a macOS popup. A *provider* is a program that answers instead, for example on your phone. Set `BESTOW_PROVIDER=/path/to/provider` or `provider = …` in `~/.config/bestow/config`. The agent still uses `bestow <id> | <command>`. See the [provider protocol](docs/provider.md).

## Security model

**What bestow guarantees**

- The value is never written to bestow's stdout unless that stdout is a pipe.
- There is no command to read a value back. bestow stores nothing.
- Every use needs your approval in a popup that shows the full command.

**What it does not protect against**

- **You approving a bad command.** The popup is the safety check. Read it. Warnings catch common leaks (`| cat`, `$(…)`), not every possible one.
- **The receiving program printing the value later**, for example `gh auth token`.
- **A malicious program with the same name as sudo/git/ssh.** `bestow-askpass` checks the caller by name, and the popup shows the caller's command line.
- **Anything already running as your user** that can read process memory.

Full threat model: [docs/security-model.md](docs/security-model.md). See [SECURITY.md](SECURITY.md) to report a vulnerability.

## Status and roadmap

`bestow` is early (v0.1). Tested on macOS with Claude Code.

- [x] `bestow <id> | cmd` with popup approval
- [x] Warnings for `$(…)` and printing consumers
- [x] `bestow-askpass` for sudo / git / ssh
- [x] English, Korean, Japanese and Simplified Chinese, following the system language
- [ ] `bestow exec <id> --env NAME -- cmd` for tools that read environment variables, with output masking
- [ ] Approve from your phone (iOS / Android) with end-to-end encryption
- [ ] Windows and Linux
- [ ] Browser extension for web logins

## Related

- [psst](https://github.com/Michaelliv/psst): a local secrets vault for agents that injects secrets as environment variables. It stores secrets and needs no approval per use. bestow stores nothing and asks every time.

## Contributing

Issues and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[Apache-2.0](LICENSE) · [NOTICE](NOTICE)
