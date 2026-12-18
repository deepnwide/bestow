# Contributing to bestow

Thanks for helping. bestow handles secrets, so the bar for changes is: **the value must never reach the agent's context.**

## Before you start

- For a bug, open an issue with the steps to reproduce.
- For a feature or a behavior change, open an issue first so we can agree on the approach.
- **Security problems: do not open a public issue.** See [SECURITY.md](SECURITY.md).

## Development

Requirements: macOS, Rust 1.85+.

```bash
./scripts/check.sh   # fmt, clippy, test, release build, pipe-refusal check (same as CI)
```

Run it automatically before every push (CI runs on Linux, so this is where the macOS build is checked):

```bash
git config core.hooksPath .githooks
```

Preview every popup text without opening a popup:

```bash
cargo run --example preview en   # or ko, ja, zh
```

Open a real popup for one case:

```bash
cargo run --example shot -- en cat   # cases: ok, cat, subst, sudo, git-user
```

## Rules for changes

- Never print, log or write a secret value except to the pipe or the askpass caller.
- Keep new user-facing text in all four languages (en, ko, ja, zh). Add it in `src/lib.rs` with `Lang::t`.
- Add or update tests for any change in parsing or warnings.
- Keep dependencies at zero unless there is a strong reason.

## Pull requests

1. Fork and create a branch.
2. Make the change with tests.
3. Run `./scripts/check.sh`.
4. Open a pull request and fill in the template.

## License of contributions

bestow is licensed under the [Apache License 2.0](LICENSE). Unless you state otherwise, any contribution you submit is licensed under the same terms (Section 5 of the License), without additional terms or conditions.
