<div align="center">

# bestow

bestow is an open-source macOS CLI. When your AI agent runs a command, check the recipient in a Mac prompt and enter your password or token. bestow passes it through standard input.

[![CI](https://github.com/deepnwide/bestow/actions/workflows/ci.yml/badge.svg)](https://github.com/deepnwide/bestow/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)

English · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

</div>

**bestow 1.0.0 · macOS CLI**

```sh
bestow github-token | gh auth login --with-token
```

github-token is a label. The token itself never goes in the command. Works on your Mac without a phone. When unpaired, bestow makes no network requests. The receiving command and custom providers can connect independently.

## Install the macOS CLI

Copy this request into Claude Code, Codex or another coding agent.

**Official signed release (recommended)**

```text
Install bestow on my Mac using the official signed release. Verify SHA-256, the Simhong signature and Apple notarization. Stop if unavailable or verification fails. Ask before replacing files, changing PATH or building from source. Run bestow demo | wc -c and let me enter a dummy value. Do not pair a phone.
https://github.com/deepnwide/bestow/releases
https://github.com/deepnwide/bestow/blob/main/INSTALL.md
```

<details>
<summary>Ask the agent to build from source instead</summary>

```text
Build and install bestow from the official repository on my Mac. Show me the commit for review. Ask before running build scripts, installing dependencies, replacing files or changing PATH. Use the source installer in that commit’s INSTALL.md. Run bestow demo | wc -c with my dummy input. Do not pair a phone.
https://github.com/deepnwide/bestow/blob/main/INSTALL.md
```

</details>

### [Release](https://github.com/deepnwide/bestow/releases)

We recommend the signed CLI from the official bestow release.

Download the macOS tar.gz for your chip and SHA256SUMS to ~/Downloads. Review the matching release tag and run this in its checkout. Replace vX.Y.Z with the downloaded tag. The installer checks SHA-256, the Developer ID signature and Apple notarization.

```sh
python3 -I scripts/install-cli.py release ~/Downloads vX.Y.Z
```

### Build from source

Install Xcode Command Line Tools and stable Rust. Review the commit and use a clean checkout. Local builds lack a distribution signature and notarization. bestow goes in ~/.local/bin. Existing files are preserved.

```sh
python3 -I scripts/install-cli.py source
```

[INSTALL.md](INSTALL.md) · [SKILL.md](skills/bestow/SKILL.md)

```sh
export PATH="$HOME/.local/bin:$PATH"
bestow --version
bestow --help
```

### Test locally

```sh
bestow demo | wc -c
```

Enter abc in the Mac prompt. The terminal should show a byte count of 3.

## Update a secret

Use `bestow <id> | command` to enter a secret on your phone or Mac without sending it directly to the AI. Check the receiving program and arguments. The shell starts that program immediately. It can show output to the agent or act on empty input after denial. Use a tool that keeps stdin private.

```sh
bestow github-token | gh auth login --with-token
bestow registry | docker login --username USER --password-stdin
```

Use `--` for updates that must wait for approval. bestow starts the program after approval and suppresses its stdout and stderr. Neither form requires administrator setup for ordinary CLIs.

Use `env-login` to update both fields together. Check the path and both key names. The phone shows separate username and password fields. For a single key, use `env-file`. Run `bestow --version` to check the build.

```sh
bestow login -- env-login .env USERNAME PASSWORD
bestow deploy-key -- env-file .env API_KEY
bestow deploy-key -- gh secret set API_KEY --repo OWNER/REPO
bestow worker-key -- wrangler secret put API_KEY --name WORKER
bestow github-token -- gh auth login --with-token
```

## Optional phone approval

Away from your Mac? Pair the optional bestow app for iOS or Android to review commands and enter values remotely. Skip this step to keep using the Mac prompt.

Each computer uses one phone. Confirming a replacement on both devices disconnects the old phone. Cancelling keeps the old connection.

```sh
bestow pair
```

Run this command on your Mac. Scan the private QR code shown on the Mac with bestow. Confirm on both devices only if all six digits match.

<details>
<summary>Ask your agent to start pairing</summary>

```text
Use my installed bestow CLI. Check bestow --help for phone support, then run bestow pair on my Mac. I will scan and confirm both codes myself. Never capture the QR, codes or secrets.
```

</details>

## Trust and storage

The value stays out of normal bestow output. A recipient can store or log what it receives. A .env file is plaintext and anyone with read access can read it later. Review paths carefully, especially for local tools and wrappers. bestow preserves your project and CLI login. It does not protect against malware running as your account.

For sudo run `bestow mac-admin -- sudo /usr/bin/command args`. The system asks for a password through bestow only when needed. A pipe to `sudo -S` cannot be verified on macOS.

For supported Apple system prompts point the askpass variable at `bestow`. It refuses unverifiable callers and incomplete commands. External providers can be set with `BESTOW_PROVIDER` or a user config. Confirm new or changed providers on the Mac.

[Security](docs/security-model.md) · [Providers](docs/provider.md) · [Security reports](SECURITY.md)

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

## Related

- [psst](https://github.com/Michaelliv/psst): a local secrets vault for agents that injects secrets as environment variables. It stores secrets and needs no approval per use. bestow asks for input each time and can update a file when explicitly requested.

## Contributing

Issues and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[Apache-2.0](LICENSE) · [NOTICE](NOTICE)
