# Security policy

Sangbook stores personal information about diggers (names, addresses, ID
numbers) and records that dealers must keep for years. We take its security
seriously.

## Supported versions

Security fixes go into the latest release. Please update to it.

## Reporting a vulnerability

Please **do not** open a public issue. Use GitHub's private
[security advisory form](https://github.com/lobojoel2003/Sangbook/security/advisories/new)
with a description, the affected version and steps to reproduce. You should
hear back within a week. Please do not include a real ledger or real personal
data in a report.

## Design summary

- The ledger is an SQLCipher database (AES-256, per-page HMAC). Its random
  256-bit key is stored only wrapped with XChaCha20-Poly1305 under keys
  derived with Argon2id (64 MiB, 3 passes) from the passphrase, and separately
  from the 160-bit recovery key. See `crates/sangbook-core/src/db/keyring.rs`.
- Backups contain the encrypted database and the wrapped keyring only.
- The desktop app talks to the core over Tauri IPC with a restrictive content
  security policy and no remote content. The developer bridge
  (`sangbook bridge`) is for development and tests only: it listens on
  127.0.0.1 and has no authentication; never expose it to a network.
- The Twilio auth token, if used, is stored inside the encrypted ledger and is
  never returned to the interface after saving.
- Purchase records are protected against edits and deletion by triggers, and
  changes are recorded in a SHA-256 hash-chained audit log.
