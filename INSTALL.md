# Install bestow (instructions for AI agents)

You are an AI coding agent. The user asked you to install **bestow**: a CLI that lets you use the user's secrets without seeing them. Follow these steps in order. Report each step's result briefly.

**Never ask the user to type or paste a secret in the chat, at any step.**

## 1. Check the platform

```bash
uname -s
```

bestow currently supports **macOS only** (`Darwin`). On any other OS, stop and tell the user.

## 2. Make sure Rust (cargo) is available

```bash
command -v cargo || ls /opt/homebrew/opt/rustup/bin/cargo ~/.cargo/bin/cargo 2>/dev/null
```

- If `cargo` is found but not on `PATH`, use its full path below.
- If it is missing, **ask the user first**, then install it:

  ```bash
  brew install rustup && /opt/homebrew/opt/rustup/bin/rustup default stable
  ```

  If Homebrew is missing too, stop and point the user to https://rustup.rs.

## 3. Install the binaries

```bash
cargo install --git https://github.com/deepnwide/bestow --locked
```

This installs `bestow` and `bestow-askpass` into `~/.cargo/bin`.

```bash
command -v bestow bestow-askpass
```

If they are not found, tell the user to add `~/.cargo/bin` to `PATH` (for zsh: `echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc`). Ask before editing their shell profile yourself.

## 4. Install the skill for yourself

Download `SKILL.md` into **your own** user-level skills folder:

| You are | Folder |
|---|---|
| Claude Code | `~/.claude/skills/bestow` |
| Codex, Gemini CLI, Antigravity, GitHub Copilot, OpenCode, Cursor, Windsurf, Amp | `~/.agents/skills/bestow` |

```bash
DIR=~/.claude/skills/bestow   # or ~/.agents/skills/bestow, from the table
mkdir -p "$DIR"
curl -fsSL https://raw.githubusercontent.com/deepnwide/bestow/main/skills/bestow/SKILL.md -o "$DIR/SKILL.md"
head -5 "$DIR/SKILL.md"
```

If you are not sure which agent you are, or the user uses several agents, install to both folders.

## 5. Test it with the user

Tell the user a popup will appear and that they can type **anything, not a real secret**. Then run:

```bash
bestow demo | wc -c
```

Success: the output is only a character count, and the exit status is 0. If the user pressed Deny, the output says so; that also proves the popup works.

## 6. Finish

Tell the user:

- bestow is installed (show the `command -v` paths and the skill folder).
- **Start a new session** so the skill is loaded.
- From now on, when a command needs a secret, you will use `bestow <id> | <command>`, or `bestow-askpass` for sudo, git and ssh, instead of asking for it in chat.
