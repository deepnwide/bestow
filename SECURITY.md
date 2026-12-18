# Security Policy

bestow exists to keep secrets out of an AI agent's context. A way for an agent to obtain a value that the user typed is a security bug.

The full threat model, including the relay server and phone apps, is in [docs/security-model.md](docs/security-model.md).

## Supported versions

| Version | Supported |
|---|---|
| 0.1.x | ✅ |

## Reporting a vulnerability

**Please do not open a public issue.**

Report privately through GitHub: [**Report a vulnerability**](https://github.com/deepnwide/bestow/security/advisories/new).

Include:

- what an agent (or another program) can do, step by step,
- the exact command line,
- your macOS version and the agent you used.

You will get a reply within 7 days. Once fixed, the advisory will be published with credit, unless you prefer to stay anonymous.

## In scope

- Getting the value into the agent's context without the user approving a command that visibly prints it.
- Bypassing the "stdout must be a pipe" check.
- Bypassing the warning for `$(…)` or printing consumers in a way the popup does not show.
- `bestow-askpass` answering a caller that should be refused.

## Out of scope

- The user approving a command that clearly prints the value.
- The receiving program printing the value later (for example `gh auth token`).
- Malware already running as the same user with access to process memory.
