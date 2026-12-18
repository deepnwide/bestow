# Provider protocol (v1)

By default, `bestow` and `bestow-askpass` ask for the value with a macOS popup.
A **provider** is an external program that answers instead: for example one that
asks on your phone, or one that shows a different UI.

The agent-facing interface does not change. It is still `bestow <id> | <command>`
and `bestow-askpass`.

## Choosing a provider

The first match wins:

1. Environment variable `BESTOW_PROVIDER=/path/to/provider`
2. Config file `~/.config/bestow/config` (or `$XDG_CONFIG_HOME/bestow/config`):

   ```ini
   provider = /usr/local/bin/bestow-remote
   ```

3. None: the built-in macOS popup.

`provider = popup` (or `BESTOW_PROVIDER=popup`) forces the built-in popup. `~/` is expanded.

## Calling convention

bestow runs the provider **without arguments**, then:

| Stream | Direction | Content |
|---|---|---|
| stdin | bestow → provider | One line of JSON (the request), then EOF |
| stdout | provider → bestow | The secret value. One trailing `\n` is removed |
| stderr | provider → bestow | Error details, shown to the user when the exit code is not 0/10/11 |

| Exit code | Meaning |
|---|---|
| `0` | Value on stdout (must not be empty) |
| `10` | The user denied the request |
| `11` | No answer in time |
| anything else | Error: bestow prints the provider path, the code and stderr |

bestow only writes the value to its own stdout after the provider exits with `0`.
bestow's stdout checks (pipe only) happen **before** the provider is called.

## Request JSON

```json
{
  "version": 1,
  "kind": "pipe",
  "id": "github-token",
  "question": null,
  "command": "bestow github-token | gh auth login --with-token",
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
| `kind` | `"pipe"` \| `"askpass"` | `bestow <id> \| cmd`, or a sudo/git/ssh askpass request |
| `id` | string \| null | The `<id>` for `pipe` |
| `question` | string \| null | The caller's prompt for `askpass`, e.g. `"Password:"` |
| `command` | string | The command line the agent ran (may contain newlines) |
| `caller` | string \| null | For `askpass`: `"sudo"`, `"git"`, `"ssh"`, or an unknown program name |
| `hidden` | bool | `false` when the question asks for a username: show the input unmasked |
| `lang` | `"en"` \| `"ko"` \| `"ja"` \| `"zh"` | The user's language |
| `message` | string | Localized text for the input screen (same as the macOS popup) |
| `warning` | string | Localized warning. If not empty, show it **before** the input and default to deny |
| `warnings` | string[] | The individual warnings, localized |
| `host` | string | Short host name of the computer that asks |

New fields may be added in later versions. Providers must ignore unknown fields.

## Security notes

- A provider **returns** a value. It never receives a secret from bestow. If an
  agent sets `BESTOW_PROVIDER` to a program of its own, that program can only
  make up a value. It cannot learn what the user would have typed.
- A provider must not print the value anywhere other than its stdout, and must
  not log it.
- Show `command` and `warning` to the user. They are the only information the
  user has to decide.
- `host` and `command` describe the user's machine and work. A provider that
  sends them over the network must encrypt them end to end.

## Minimal example

```sh
#!/bin/sh
# Test provider: reads the request and answers with a fixed value.
req=$(cat)
printf '%s\n' "$req" > /tmp/last-request.json   # for debugging only, never in production
printf 'value-from-provider\n'
```

```bash
BESTOW_PROVIDER=./my-provider.sh bestow demo | wc -c   # prints 19
```

## Library

The `bestow` crate exposes the same types for Rust providers:
`bestow::provider::{Request, Kind, run_provider, obtain}`, plus `bestow::ask`
for the built-in popup.
