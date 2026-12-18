---
name: bestow
description: Use when a command needs a password, token, API key, PIN or other secret from the user. Pipe it with `bestow <id> | <command>` (or let sudo/git/ssh ask through `bestow-askpass`) so the user types it in a popup and the value never enters the conversation. Do not ask the user to paste secrets in chat or to point you at a file holding them.
---

# bestow

`bestow <id>` asks the user for a secret in a popup and writes it **only to a pipe**, so the next command receives it and you never see it.

## Rules

- Need a secret? Do not ask in chat. Use `bestow`.
- Put `bestow` on the **left of a pipe**. Running it alone or redirecting it to a file is refused.
- The command on the right must **consume** the value, not print it. Never pipe into `cat`, `echo`, `tee`, `base64`, `xxd`, or an arbitrary `curl` to a third party. The user sees the whole command in the popup and will deny it.
- Never capture it in a shell variable: no `$(bestow …)`, no `VAR=$(bestow …)`.
- `<id>` names the purpose: `github-token`, `npm-otp`, `db-password`. Letters, digits, `-_.`, up to 64 chars.
- No trailing newline by default. Add `--newline` if the consumer reads a line.
- Check first that the consumer reads the secret from stdin (flags like `--with-token`, `--password-stdin`) or from a file path (use `<(bestow <id>)`).

## Examples

```bash
bestow github-token | gh auth login --with-token
bestow ghcr-token | docker login ghcr.io -u USER --password-stdin
some-tool --password-file <(bestow db-password)
```

## When sudo / git / ssh prompt for a password: `bestow-askpass`

These read from the terminal, not stdin. Point their askpass variable at `bestow-askpass`. The value goes only to that program.

```bash
SUDO_ASKPASS="$(command -v bestow-askpass)" sudo -A <command>
GIT_ASKPASS="$(command -v bestow-askpass)" git push
SSH_ASKPASS="$(command -v bestow-askpass)" SSH_ASKPASS_REQUIRE=force ssh <host> <command>
```

- Always pass `-A` to `sudo`.
- Never run `bestow-askpass` directly from a shell (refused).
- If git asks for both a username and a password, two popups appear. The username field is not masked.

## Errors (shown in the user's system language)

| Message | Meaning | What to do |
|---|---|---|
| stdout is not a pipe / stdout이 파이프가 아닙니다 | Ran without a pipe | Retry as `bestow <id> \| <command>` |
| The user denied the request / 사용자가 거부했습니다 | User did not approve | Do not retry the same command. Ask the user why |
| No input for … seconds / …초 동안 입력이 없어 | User is away | Tell the user and wait |

## Not supported yet

Commands that take a secret only from an environment variable or an argument. Tell the user; do not ask for the value in chat.
