# Changelog

All notable changes to Sangbook are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the app follows
[Semantic Versioning](https://semver.org/). State rules files carry their own
CalVer versions (`YYYY.MM.PATCH`) and are listed under the app release that
first shipped them.

## [Unreleased]

## [1.0.0] - 2026-12-17

The first release: a complete buying-table ledger for licensed wild ginseng
dealers in the 19 export states.

### Added

- **Buying table** with keyboard-wedge PDF417 ID scanning (AAMVA versions 1–10,
  robust to scanners that drop control characters), live readings from
  legal-for-trade serial/USB scales (A&D, Ohaus, Mettler Toledo SICS, CAS, Adam
  and others, streaming or polled), manual entry, and a built-in training scale.
- **Live compliance checks** against the dealer's state rules: green and dry
  buying windows (including weekday-anchored dates such as Illinois' "first
  Saturday in September"), harvest year and month, photo ID and expiry, digger
  licenses, landowner permission and public-land permits, out-of-state
  certificates of origin, scale legality and stability, the plant-rule
  attestation, dealer license expiry and state-issued form numbers. Blocking
  findings need a written reason to override where the rules allow it.
- **Encrypted ledger** (SQLCipher, AES-256) with an envelope-wrapped key:
  unlock with a passphrase (Argon2id) or a printed recovery key; change the
  passphrase or rotate the recovery key without re-encrypting; encrypted
  single-file backups and restore; auto-lock when idle.
- **Records that hold up**: purchases can only be voided with a reason, never
  edited or deleted; a hash-chained, append-only audit log with verification;
  HMAC verification codes on receipts and forms.
- **State-issued serial numbers** (e.g. Kentucky's five-digit forms) used in
  order, with low-stock warnings; dealer-generated serials elsewhere.
- **Printable forms** from versioned layouts: a generic purchase record, a
  Kentucky purchase form and a landowner permission form, with all copies.
- **Receipts** for 80 mm thermal or letter printers with season-to-date totals
  and a QR code, and texted receipts through Twilio with an offline outbox.
- **Certification batches** with green-to-dry tracking against the state's
  ratio, sealing, dried weight, certificates and state weight receipts, and a
  certification packet (PDF cover, ledger and form copies, plus CSV).
- **Sales** from certified lots with remaining-weight checks.
- **Annual report** by county of harvest and by month with certificates, sales
  and inventory (PDF and CSV), and ledger CSV export.
- **Digger profiles** with permissions, attached scans, sales history and a
  printable season record.
- **State rules 2026.12.0** for AL, AR, GA, IA, IL, IN, KY, MD, MN, MO, NC, NY,
  OH, PA, TN, VA, VT, WI and WV, with sources, county lists and a JSON Schema;
  all marked `draft` pending confirmation by each state program. Install a
  newer rules file from the app without updating it.
- **`sangbook` CLI**: `rules validate|list|show`, `id parse`, `scale parse`,
  `version`, and `bridge` (the command API over HTTP for development and
  end-to-end tests).
- **Fictional demo ledger** for training, screenshots and tests.
- CI for formatting, linting, unit, end-to-end and rules checks on Linux,
  macOS and Windows; tagged releases build installers for all three.

[Unreleased]: https://github.com/lobojoel2003/Sangbook/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/lobojoel2003/Sangbook/releases/tag/v1.0.0
