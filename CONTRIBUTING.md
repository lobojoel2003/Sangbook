# Contributing to Sangbook

Thank you for helping. Sangbook is used for legal records, so correctness and
clarity come first.

## Ways to help

- **Correct a state's rules.** The most valuable contribution. See
  [docs/state-coordinators.md](docs/state-coordinators.md). Please cite the
  statute, rule or agency page for every change.
- **Report a bug** with the steps, what you expected and what happened. Never
  attach a real ledger, real digger details or ID scans.
- **Add hardware support**: a scale output format (add a line to the tests in
  `crates/sangbook-core/src/scale.rs`) or an ID quirk (`aamva.rs`).
- **Improve the interface or documentation.**

## Getting set up

See [Development](README.md#development) in the README. In short:

```bash
npm ci
```

```bash
npm run tauri dev
```

or, for a browser against a fictional demo ledger (passphrase `ginseng demo`):

```bash
npm run dev:browser
```

## Before you open a pull request

- `cargo fmt --all`, then `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test`
- `npm run typecheck && npm test && npm run build`
- `npm run rules:validate` if you touched `rules/`
- `SANGBOOK_BIN=target/debug/sangbook npm run test:e2e` for interface changes
- Add an entry under **Unreleased** in [CHANGELOG.md](CHANGELOG.md).

Keep pull requests focused. Write commit messages in the imperative
(`Add Ohaus SICS polling`), and explain *why* in the body when it is not
obvious.

## Design principles

- **The buying table works offline.** Nothing may require a network connection
  except optional texted receipts, which queue.
- **Records are append-only.** Never add a way to edit or delete a recorded
  purchase; void and re-enter instead. Every state change goes in the audit log.
- **Rules are data.** State-specific behaviour belongs in `rules/states/*.json`
  and `rules/forms/*.json`, not in code. If a state needs something the schema
  cannot express, extend the schema (with a test) rather than special-casing.
- **Plain language.** Findings tell the dealer what is wrong and what to do.
- **Money and weight are exact.** Integers (cents, milligrams) end to end.

## Licensing of contributions

By contributing you agree that your contributions to the application are
licensed under GPL-3.0-or-later, and contributions under `rules/` under
Apache-2.0, matching the existing files.
