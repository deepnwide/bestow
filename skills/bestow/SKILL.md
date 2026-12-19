---
name: bestow
description: Choose a purpose label yourself, then request fresh input through bestow's popup or paired phone and deliver it directly to an approved stdin receiver. Use the same bestow executable for sudo, SSH and Git password prompts.
---

# bestow

Install only `bestow`. Askpass is built in. Do not install a separate helper or run an askpass subcommand. When upgrading, replace the agent skill with the matching version after user approval.

Prefer the official signed bestow release matching this skill. Stop if it is unavailable or fails verification. Ask before building from reviewed source. Do not probe the relay or check for updates to detect pairing. Use local `bestow phone list` and only start `bestow pair` at the user's request. Each computer pairs with one phone. Replacing it disconnects the previous phone after mutual confirmation. Follow [the installation guide](../../INSTALL.md) when setting it up. Check the user's identity and repository rules before selecting a receiver. Preserve required organization wrappers and accounts. If they are incompatible, stop and explain the missing trusted integration.

- Never request secrets in chat, read them back, log them, or put them in arguments or environment variables.
- Choose `<id>` yourself from the purpose of the request, e.g. `typesafe-dev-key` or `anthropic-dev-key`. It is a nonsecret label shown to the user. No registration is needed. Never ask the user for a Bestow ID or try to list saved secrets. The built-in flow asks for fresh input on every call, even with the same label.
- Before prompting, identify the intended recipient and its private input method. If the destination or environment is unclear, ask about that. For two independent keys, request each separately. A label alone cannot supply a key to a test harness.
- Default to `bestow <id> [--newline] | command [args]`, for example `bestow registry | docker login --username USER --password-stdin`. Keep the label to 1–64 ASCII letters, digits, dots, underscores or hyphens. Use pipefail and check the receiving command's status. The receiver starts immediately and its output is visible. Only use commands that keep stdin private and safely handle EOF.
- Use `bestow <id> [--newline] -- command [args]` for updates that must not start on denial or whose output needs suppression. On failure do not retry with a weaker delivery method.
- For GitHub Actions use `bestow deploy-key -- gh secret set DEPLOY_KEY --repo OWNER/REPOSITORY`. Verify the exact destination. The user reviews the executable and all arguments before supplying the value. Consumer stdout and stderr are suppressed. Report success only on exit 0. Never use an agent-selected API host.
- For a named Worker use `bestow deploy-key -- wrangler secret put API_KEY --name WORKER`. For an explicitly requested GitHub login use `bestow github-token -- gh auth login --with-token`. Preserve required wrappers, existing login configuration and project directory. Never switch users just to make a command succeed.
- For a username and password in the same file, use `bestow login -- env-login .env.local USERNAME PASSWORD`. Verify the path and both key names before approval. The phone provides two fields. Both keys change atomically or neither does. Never put either value on the command line. Do not reissue a pending request to check progress.
- To update a project file use `bestow deploy-key -- env-file .env.local API_KEY` from the intended directory. Confirm the path and key. Do not read back, print, stage or upload the file. It stores plaintext and can be read later by anyone with access. The receiving service or tool may also log independently.
- Never capture bestow output, store it in a variable, use command or process substitution, route it through a printer, or change input providers on behalf of the user. Review the first or changed receiver with the user. Never report a secret as updated on denial or a failed pipeline.
- For sudo use `bestow mac-admin -- sudo /usr/bin/command args` only for a specific user-authorized operation. Never pipe to `sudo -S` or set SUDO_ASKPASS manually. The system decides whether authentication is needed. Do not assume a prompt appeared. Check the exit code and verify the effect separately.
- For SSH or Git set the corresponding askpass variable to the absolute path of the same verified `bestow` executable for that command only, e.g. `GIT_ASKPASS="$(command -v bestow)" git fetch`. Never simulate a password prompt. Do not change global configuration. If caller identity or the complete command cannot be verified, stop.
- Keep pairing QR codes and comparison digits off the transcript. The user compares and confirms on both devices.
