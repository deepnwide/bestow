# Install bestow on macOS

Use a reviewed checkout of [deepnwide/bestow](https://github.com/deepnwide/bestow) at the intended release commit. Check the repository owner, version, and full commit ID independently. A mutable branch or checksum next to a download alone cannot establish origin. Keep any existing installation until verification succeeds.

Prefer the signed CLI distributed by bestow. If a compatible release is missing or fails verification, stop. Build from source only as a separate, deliberate choice. Both install `bestow` in `~/.local/bin`. Run Python 3 from the root of the reviewed checkout. If it lacks `scripts/install-cli.py`, stop. Both installation paths work locally without a phone.

## Signed GitHub release

1. Open [GitHub Releases](https://github.com/deepnwide/bestow/releases) and select a compatible macOS release. Check that the tag points to your reviewed commit. Download `SHA256SUMS` and `bestow-vX.Y.Z-macos-arm64.tar.gz` (Apple Silicon) or `bestow-vX.Y.Z-macos-x86_64.tar.gz` (Intel) into `~/Downloads`. Use a native terminal on Apple Silicon.
2. Replace `vX.Y.Z` with that exact tag. The installer verifies the digest, archive entries, architecture, the Developer ID signature and Apple notarization before installing. It does not run downloaded code.

```sh
python3 -I scripts/install-cli.py release ~/Downloads vX.Y.Z
```

## Build from source

Install Xcode Command Line Tools and current stable Rust. Select a clean checkout at a reviewed commit. Building runs code from that checkout and its locked dependencies. This path requires no published binaries. Source builds report `-dev` and lack distribution signing and notarization. A rebuild with a different signing identity may lose access to an existing pairing. Keychain operations stop if access requires a password prompt.

```sh
python3 -I scripts/install-cli.py source
```

The installer runs `cargo build --release --locked --bins` in an isolated target directory. To inspect that command or use a different build process, see [the installer](scripts/install-cli.py).

## Check bestow locally

Neither path changes shell settings or overwrites an existing installation. For updates, pass `--bin-dir "$HOME/.local/bestow-next"` **before** `release` or `source` to stage bestow in a new directory. Compare the versions before switching PATH to that directory. Keep the old file for rollback. For a first install, enable the default directory in this shell:

```sh
export PATH="$HOME/.local/bin:$PATH"
command -v bestow
bestow --version
bestow --help
```

Confirm the printed paths, version and commit prefix. Copy [the skill](skills/bestow/SKILL.md) from that same checkout to the agent's skills directory, such as `~/.agents/skills/bestow/SKILL.md`. Do not silently replace an existing skill.

For a local delivery check use `bestow demo | wc -c` and enter a dummy value. You should see its byte count.

## Shell pipelines

```sh
bestow github-token | gh auth login --with-token
bestow registry | docker login --username USER --password-stdin
```

Use `set -o pipefail` in bash or zsh and check both exit statuses. The receiver starts immediately and may act on EOF even if you decline. Its output is visible to the agent. Only use commands that keep stdin private. bestow checks the immediate reader on macOS. For wrappers that change processes, commands that print their input, or updates where empty input could change state, use direct delivery below. Never use a real value to test a pipe.

## Remote updates

Review the destination in the Mac popup or on your paired phone. Use a short, nonsecret ID. Never put the value itself into the command. Avoid adding secret files to source control.

```sh
bestow login -- env-login .env.local USERNAME PASSWORD
bestow deploy-key -- env-file .env.local API_KEY
bestow deploy-key -- gh secret set DEPLOY_KEY --repo OWNER/REPOSITORY
bestow worker-key -- wrangler secret put API_KEY --name WORKER
bestow github-token -- gh auth login --with-token
```

- The file form accepts a single-line value for a named key in `.env` or `.env.*`. Use straightforward UTF-8 assignments. Avoid shell expressions, multiline values, embedded single quotes and trailing backslashes. It will create a missing file with mode 0600. A successful update keeps other keys and replaces the target assignment, including any inline comment on that line. Readers of the file can obtain the saved plaintext.
- Use the normal `gh` or `wrangler` installation. bestow checks the first PATH match or the explicit path in conventional user, Homebrew and system bin directories, checks ownership and permissions, shows the full command, and rechecks the executable digest. For a local wrapper, review its origin before approving. Do not bypass a required organization wrapper. Preserve the intended account and project. Login changes stored credentials, so use it only when requested.
- With direct delivery, the GitHub commands target github.com. The repository and Worker name must be explicit. These tools retain the working directory and normal CLI login. Inherited command tracing and some injection variables are removed. A tool can still read local settings or log independently. Verify the destination in advance. An interrupted remote command may have reached its service even if the local exit code indicates failure.
- An optional [GitHub CLI v2.108.0](https://github.com/cli/cli/releases/tag/v2.108.0) installer, `python3 -I scripts/install-gh-receiver.py`, verifies the official ZIP digest and GitHub Developer ID and adds a separate copy in `~/.local/share/bestow/gh`. It does not overwrite other tools. Use only if your account policy allows this copy. The short name respects PATH first.
- Direct delivery (`bestow ID -- command [args]`) starts the tool after approval, discards stdout and stderr, and checks its exit status. Ordinary installed CLIs need no root policy. Known printing commands and inline interpreters are rejected. Review the actual program and flags even when you have used it before.
- [Provider settings](docs/provider.md) describe user and administrator configuration.

## SSH, sudo and Git

For a user-authorized administrator command run `bestow mac-admin -- sudo /usr/bin/command args`. Use the absolute path of a protected executable or its name in the standard system directories. bestow starts sudo with a dedicated askpass channel. Never pipe to `sudo -S` or set SUDO_ASKPASS manually. The system can run a passwordless command without prompting. Output is suppressed, so check the exit code and verify the result separately.

For SSH and Git use the absolute bestow path in the corresponding askpass variable. When upgrading from 0.1, update any old helper paths and replace the old agent skill with the one from the same release after reviewing the changes. Only the `bestow` executable is required. There is no askpass subcommand. The installer does not edit your shell configuration.

## Optional phone approval

Only pair at the user’s request. Check that `bestow --help` lists `bestow pair`. Run `bestow pair` on the Mac, then let the user scan the private QR in the iOS or Android app and compare all six digits on both screens. Never capture either code. Without a paired phone the CLI makes no external requests. A separately configured provider or receiving command can still use the network.
