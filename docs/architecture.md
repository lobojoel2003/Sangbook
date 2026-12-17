# Architecture

Sangbook is a Rust core with two front ends.

```
src/                 React + TypeScript interface (Vite)
src-tauri/           Desktop shell (Tauri 2): window, IPC, dialogs, print, open
crates/sangbook-core Domain logic, storage, rules, PDF, hardware
crates/sangbook-cli  `sangbook` CLI and the developer HTTP bridge
rules/               State rules, form layouts, JSON Schemas (Apache-2.0)
e2e/                 Playwright end-to-end tests
scripts/             Rules schema check, version sync, README screenshots
```

## One command surface

Every operation is a named command with JSON arguments, handled by
`sangbook_core::api::App::call`. The desktop shell exposes it as a single
Tauri command (`invoke("call", { cmd, args })`) and runs it on a worker
thread; the CLI's `bridge` exposes the same dispatcher as `POST /api/<cmd>` on
localhost so the interface can run in a browser for development and tests. The
interface (`src/api.ts`) picks the transport automatically.

Errors come back as `{ code, message }` with stable codes (`LOCKED`,
`BLOCKED`, `BAD_CREDENTIALS`, ...).

## Core modules

| Module | Responsibility |
|---|---|
| `db` | SQLCipher store, migrations (`PRAGMA user_version`), all ledger queries; `db::keyring` wraps the data key. |
| `rules` | Loads embedded rules (compiled in by `build.rs`) plus newer installed files; semantic validation. |
| `compliance` | Turns a purchase draft + rules + digger + permission + scale into findings. |
| `dates` | Month-day and weekday-anchored windows that may wrap past New Year; season years. |
| `aamva` | PDF417 driver's license / ID parsing. |
| `scale` | Scale line protocols and the serial reader thread; the training scale. |
| `pdf`, `forms`, `reports` | A small PDF writer, form layout rendering, packets, reports, CSV. |
| `receipt`, `outbox` | Receipts with QR codes; queued SMS through Twilio. |
| `audit` | Hash-chained append-only log. |
| `demo` | The fictional demo ledger. |

## Data integrity

- Weights are integer milligrams, money is integer cents, totals use
  round-half-up integer arithmetic shared with the interface.
- `purchases` rows cannot be deleted, and their recorded facts cannot be
  updated (SQL triggers). Voiding sets a flag and a reason.
- Each purchase stores a snapshot of the digger's details and the rules
  version it was checked against, so old records print exactly as recorded.
- The audit log hash-chains every entry; `audit_verify` recomputes the chain.

## Build metadata

`crates/sangbook-core/build.rs` embeds the version, the CI build number
(`SANGBOOK_BUILD_NUMBER`), the commit (`SANGBOOK_COMMIT`), the channel and the
build date. They appear in *Settings → About*, `sangbook version` and PDF
metadata.
