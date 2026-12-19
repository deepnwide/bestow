# Provider protocol (v1)

By default, `bestow` asks for the value with a macOS popup.
A **provider** is an external program that answers instead: for example one that
asks on your phone, or one that shows a different UI.

## Choosing a provider

By default bestow uses its own popup and any confirmed phone. A provider controls the input screen and can read everything entered into it. Treat it as trusted software. An administrator can provision `/private/etc/bestow/config` containing `provider = /absolute/path` and `/private/etc/bestow/allow` containing `provider SHA256 /absolute/path`. Use a lowercase hex digest. All paths and parents must be canonical, root-owned and not writable by group or others. A separate `receiver SHA256 /absolute/path` entry permits a custom stdin consumer. Never authorize an interpreter or a tool that reads untrusted scripts.

An installed administrator policy takes precedence. Otherwise set `BESTOW_PROVIDER` to an absolute path, or put `provider = /absolute/path` in `~/.config/bestow/config` (or `$XDG_CONFIG_HOME/bestow/config`). The environment setting wins. `~/` expands against the OS account directory. `popup` selects the built-in flow, including a previously paired phone. Leave both unset for the default.

On first use or a change of path or SHA-256, confirm the external provider in a separate Mac dialog before it receives any request. Cancel or timeout stops delivery. Local config and executable files must belong to the current user or root and disallow group and other writes. Providers run with a clean environment from the filesystem root. The local trust record in `~/.bestow-trust` contains executable paths and digests. A process with the same account can modify it. Use only trusted providers that display each request, its warnings and its full destination and require explicit approval.

## Calling convention

bestow runs the provider **without arguments**, then:

| Stream | Direction | Content |
|---|---|---|
| stdin | bestow → provider | One line of JSON (the request), then EOF |
| stdout | provider → bestow | The secret value. One trailing `\n` is removed |
| stderr | provider → bestow | Discarded |

| Exit code | Meaning |
|---|---|
| `0` | Value on stdout (must not be empty) |
| `10` | The user denied the request |
| `11` | No answer in time |
| anything else | Generic localized error |

The approved target receives the value only after exit 0. The wire name `pipe` covers both shell pipelines and direct delivery.

## Request JSON

```json
{
  "version": 1,
  "kind": "pipe",
  "id": "github-token",
  "question": null,
  "command": "/usr/local/bin/gh auth login --with-token",
  "caller": null,
  "hidden": true,
  "lang": "en",
  "message": "An agent is asking for a secret.\n\nid: github-token\n\nCommand to run:\n…",
  "warning": "",
  "warnings": [],
  "host": "my-mac"
}
```

| Field | Type | Meaning |
|---|---|---|
| `version` | number | Protocol version, currently `1` |
| `kind` | `"pipe"` \| `"askpass"` | A shell pipeline, `bestow <id> -- cmd`, or a sudo/git/ssh askpass request |
| `id` | string \| null | The `<id>` for `pipe` |
| `question` | string \| null | The caller's prompt for `askpass`, e.g. `"Password:"` |
| `command` | string | The reviewed destination and complete command |
| `caller` | string \| null | For `askpass`: `"sudo"`, `"git"`, `"ssh"` |
| `hidden` | bool | `false` when the question asks for a username: show the input unmasked |
| `lang` | `"en"` \| `"ko"` \| `"ja"` \| `"zh"` | The user's language |
| `message` | string | Localized text for the input screen (same as the macOS popup) |
| `warning` | string | Localized warning. If not empty, show it **before** the input and default to deny |
| `warnings` | string[] | The individual warnings, localized |
| `host` | string | Short host name of the computer that asks |

New fields may be added in later versions. Providers must ignore unknown fields.

## Security notes

Never log the request or value. Display the full command and warnings, deny by default, and encrypt any remote communication end to end. A provider can replace the input UI, so a compromised provider could phish a user.
