<p align="center">
  <img src="docs/images/banner.png" alt="Sangbook — purchase records and certification for licensed wild ginseng dealers" width="100%">
</p>

<p align="center">
  <a href="https://github.com/lobojoel2003/Sangbook/actions/workflows/ci.yml"><img src="https://github.com/lobojoel2003/Sangbook/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/lobojoel2003/Sangbook/releases/latest"><img src="https://img.shields.io/github/v/release/lobojoel2003/Sangbook?label=release&color=1b4d39" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/app-GPL--3.0--or--later-1b4d39" alt="App license: GPL-3.0-or-later"></a>
  <a href="rules/LICENSE"><img src="https://img.shields.io/badge/state%20rules-Apache--2.0-b82a25" alt="Rules license: Apache-2.0"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-555" alt="Windows, macOS and Linux">
</p>

**Sangbook** replaces the paper purchase pad at a ginseng buying table. The dealer scans the digger's ID, reads the weight straight from a legal-for-trade scale, and Sangbook checks the purchase against the state's season, ID and landowner-permission rules *before* any money changes hands. Every purchase lands in an encrypted ledger, rolls into certification batches that track green-to-dry weight, and at the end of the season the state's annual report comes out complete. Diggers get a printed or texted receipt and a record of their own season.

It is a desktop app for Windows, macOS and Linux that works with no internet connection. The state rules and printable form layouts are open, versioned data files, so a state ginseng coordinator can correct their own state.

<p align="center">
  <img src="docs/images/buying-table.png" alt="The buying table: a scanned seller, a stable reading from the scale, and every check passing" width="100%">
</p>

## Contents

- [Why Sangbook exists](#why-sangbook-exists)
- [What it does](#what-it-does)
- [Download and install](#download-and-install)
- [A day at the buying table](#a-day-at-the-buying-table)
- [Hardware](#hardware)
- [State rules](#state-rules)
- [Security and privacy](#security-and-privacy)
- [How it is built](#how-it-is-built)
- [Development](#development)
- [Versioning, builds and releases](#versioning-builds-and-releases)
- [Limitations and roadmap](#limitations-and-roadmap)
- [License](#license)

## Why Sangbook exists

Wild American ginseng (*Panax quinquefolius*) is dug legally in 19 states and sold through state-licensed dealers. Because it has been listed on CITES Appendix II since 1975, roots must be certified by the state they were dug in before they leave it, and wild roots are worth about $27 million a year wholesale ([USFWS](https://www.fws.gov/sites/default/files/documents/factsheet-american-ginseng-harvesters-dealers-exporters.pdf)).

The paperwork falls on the dealer. In Kentucky every purchase goes on a serial-numbered paper form recording the digger's name, photo ID, county, harvest year and green or dry weight from a legal-for-trade scale, and the dealer keeps it for five years ([Kentucky dealer guide](https://www.kyagr.com/marketing/documents/GIN_DealerGuide.pdf)).

Enforcement is active. Indiana alone had 1,192 diggers and 17 dealers in 2024–25, an average price of $608 per dry pound, and 45 violations for closed-season digging, quotas and missing landowner consent ([Indiana DNR](https://secure.in.gov/dnr/nature-preserves/files/np-ginseng-indiana-summary-2024-2025.pdf)). In October 2026 the North Carolina Wildlife Resources Commission charged 71 people with illegally harvesting ginseng ([WLOS](https://wlos.com/news/local/71-people-charged-illegally-harvesting-ginseng-north-carolina-wildlife-resources-commission-law-enforcement-division-6400-pounds-seized-wild-appalachian-mountains)).

Indiana built its own online portal; most states still run on paper. We found no tool that serves dealers in more than one state, and no open-source ginseng trade project on GitHub.

## What it does

| | |
|---|---|
| **Buying table** | Scan the PDF417 barcode on a driver's license or state ID (AAMVA versions 1–10) to fill in the seller, read weights live from a serial/USB legal-for-trade scale (A&D, Ohaus, Mettler Toledo SICS, CAS, Adam and others), and see the total as you type the price. |
| **Live compliance checks** | Green and dry buying windows, harvest year and month against the digging season, photo ID and expiry, digger licenses, landowner permission or public-land permits, out-of-state certificates of origin, scale legality and stability, the plant-rule attestation, and state-issued form numbers. Blocking problems stop the purchase; where the rules allow it, the dealer can override with a written reason that is stored with the record. |
| **State forms** | Prints the state's purchase record (all copies) and a landowner permission form from versioned layouts, with the dealer's state-issued serial numbers where the state issues them. |
| **Receipts** | An 80 mm thermal or letter receipt with the seller's season-to-date totals and a QR verification code; or a texted receipt that waits in an outbox until the buying table is back online. |
| **Certification batches** | Group purchases into lots, record the dried weight, see the green-to-dry ratio against the state's typical ratio, record the certificate or weight receipt, then sell from the certified lot. |
| **Certification packet** | One PDF with a cover summary, the purchase ledger for the lot and the state copy of every purchase form, plus a CSV, ready for the appointment or to send ahead. |
| **Annual report** | Purchases by county of harvest and by month, certificates, sales and inventory, as PDF and CSV, with the due date from the state's rules. |
| **Digger records** | Each digger's profile, permissions (with an attached scan), sales history and a printable season record. |
| **Records that hold up** | Purchases cannot be edited or deleted, only voided with a reason. Every change goes into an append-only audit log whose entries are chained with SHA-256. |

<table>
  <tr>
    <td width="50%"><img src="docs/images/overview.png" alt="Overview with buying windows, deadlines and season totals"></td>
    <td width="50%"><img src="docs/images/checks.png" alt="A blocked purchase: past-season green roots and an expired ID awaiting a written override"></td>
  </tr>
  <tr>
    <td><b>Overview.</b> Buying windows, coming deadlines, season totals and what still needs batching.</td>
    <td><b>Checks.</b> Problems are explained in plain language; overridable ones need a written reason.</td>
  </tr>
  <tr>
    <td><img src="docs/images/receipt.png" alt="A recorded purchase with its receipt"></td>
    <td><img src="docs/images/batch.png" alt="A certification batch tracking green-to-dry weight"></td>
  </tr>
  <tr>
    <td><b>Receipt.</b> Printed or texted, with the seller's season to date and a verification code.</td>
    <td><b>Certification.</b> Green bought ÷ ratio + dry bought = expected dry, against the measured weight.</td>
  </tr>
  <tr>
    <td><img src="docs/images/ledger.png" alt="The ledger of purchase records"></td>
    <td><img src="docs/images/reports.png" alt="The annual report by county and month"></td>
  </tr>
  <tr>
    <td><b>Ledger.</b> Search, filter, void with a reason, reprint forms, export CSV.</td>
    <td><b>Reports.</b> The state annual report, ready as PDF and CSV.</td>
  </tr>
</table>

<details>
<summary><b>Printed output</b>: purchase form, certification packet and annual report</summary>
<br>
<p align="center">
  <img src="docs/images/form-purchase.png" alt="Kentucky purchase form, dealer copy" width="32%">
  <img src="docs/images/form-packet.png" alt="Certification packet cover page" width="32%">
  <img src="docs/images/form-annual.png" alt="Annual report first page" width="32%">
</p>
</details>

## Download and install

Download the installer for your computer from the [latest release](https://github.com/lobojoel2003/Sangbook/releases/latest):

| System | File | Notes |
|---|---|---|
| Windows 10/11 | `Sangbook_x.y.z_x64-setup.exe` or `Sangbook_x.y.z_x64_en-US.msi` | Windows may show SmartScreen for a new publisher: choose **More info → Run anyway**. |
| macOS 10.15+ (Apple silicon) | `Sangbook_x.y.z_aarch64.dmg` | The app is not notarized yet: the first time, right-click the app and choose **Open**. |
| macOS (Intel) | `Sangbook_x.y.z_x64.dmg` | As above. |
| Linux | `.AppImage`, `.deb` or `.rpm` | The AppImage runs on most distributions; make it executable first. |

Each release also carries the `sangbook` command-line tool for every platform, the state rules bundle, and `SHA256SUMS.txt` to check your download.

On first launch Sangbook asks for your licensed state, your dealer license and a passphrase, then shows a **recovery key** to write down. Keep it somewhere safe and away from the computer: it is the only other way into your records if the passphrase is forgotten.

<p align="center">
  <img src="docs/images/setup.png" alt="First run: choosing the state you are licensed in" width="80%">
</p>

## A day at the buying table

1. **Before the season.** Enter your dealer license (Settings → Dealer), connect the scale and record its NTEP certificate (Settings → Scale), and, in states that issue serial-numbered forms such as Kentucky, enter each block of form numbers you receive (Settings → Forms).
2. **A digger arrives.** Scan the back of their ID. New diggers are created from the barcode; returning diggers are found by their ID number. Pick or add their landowner permission (with an optional scan of the signed slip), or mark the roots as from their own land or a public-land permit.
3. **Weigh and price.** Choose green or dry, put the roots on the scale, wait for *Stable* and capture. Type the price per pound; the total follows exactly the rounding the ledger uses.
4. **Check and record.** The checks panel turns green when everything is in order. Record the purchase, then print the receipt and the state form, or text the receipt.
5. **After the buying.** Group purchases into certification batches, record dried weights, print the certification packet for your appointment, and record the certificate. At the end of the season, print the annual report.

Sangbook locks itself after 15 idle minutes (configurable), and *Settings → Security & backup* writes an encrypted backup file you can keep on a USB stick or in cloud storage.

## Hardware

- **ID scanner.** Any 2D barcode scanner that reads PDF417 and types into the computer as a keyboard (the default for most USB and Bluetooth scanners). Sangbook detects the scan by itself; you do not need to click anywhere first.
- **Scale.** A legal-for-trade (NTEP Class III or better) scale with RS-232 or USB-serial output. Sangbook understands continuous output and print-on-demand commands (`P`, `Q`, `SI`, `W`), with stability flags. Without a connected scale you can type the reading; Sangbook notes that the weight was entered by hand. A training scale is built in for practice.
- **Printer.** Any printer for forms and reports (PDF). Receipts print through the system print dialog, sized for 80 mm thermal paper or letter.

## State rules

Each of the 19 states approved to export wild ginseng ships as a JSON file in [`rules/states`](rules/states). A file holds the digging season, green and dry buying windows (including rules like *the first Saturday in September*), digger licensing and ID, landowner permission and public-land access, plant rules, record-keeping fields and retention, certification and weight-receipt dates, reporting deadlines, county lists, and the primary sources it was compiled from.

| | State | Agency | Digging season | Buy green | Buy dry | Records kept | Status |
|---|---|---|---|---|---|---|---|
| AL | Alabama | Alabama Department of Agriculture & Industries | Sep 1 – Dec 31 | Sep 15 – Mar 31 | Sep 15 – Mar 31 | 5 yr | draft |
| AR | Arkansas | Arkansas Department of Agriculture | Sep 1 – Dec 1 | Sep 15 – Mar 31 | Sep 15 – Mar 31 | 3 yr | draft |
| GA | Georgia | Georgia Department of Natural Resources | Sep 1 – Dec 31 | Sep 1 – Mar 31 | Sep 1 – Mar 31 | 5 yr | draft |
| IA | Iowa | Iowa Department of Natural Resources | Sep 1 – Oct 31 | Sep 1 – Nov 20 | Sep 1 – Mar 15 | 3 yr | draft |
| IL | Illinois | Illinois Department of Natural Resources | 1st Sat ≥ Sep 1 – Nov 1 | 1st Sat ≥ Sep 1 +14d – Mar 1 | 1st Sat ≥ Sep 1 +14d – Mar 1 | 3 yr | draft |
| IN | Indiana | Indiana Department of Natural Resources | Sep 1 – Dec 31 | Sep 1 – Mar 31 | Sep 1 – Mar 31 | 5 yr | draft |
| KY | Kentucky | Kentucky Department of Agriculture | Sep 1 – Dec 1 | Sep 1 – Mar 31 | Sep 15 – Mar 31 | 5 yr | draft |
| MD | Maryland | Maryland Department of Agriculture | Sep 1 – Dec 1 | Sep 1 – Mar 31 | Sep 1 – Mar 31 | 3 yr | draft |
| MN | Minnesota | Minnesota Department of Natural Resources | Sep 1 – Dec 31 | Sep 1 – Dec 31 | Sep 1 – Mar 31 | 5 yr | draft |
| MO | Missouri | Missouri Department of Conservation | Sep 1 – Dec 31 | Sep 1 – Mar 15 | Sep 15 – Mar 15 | 3 yr | draft |
| NC | North Carolina | N.C. Department of Agriculture & Consumer Services | Sep 1 – Dec 31 | Sep 1 – Mar 31 | Sep 15 – Mar 31 | 5 yr | draft |
| NY | New York | New York State Department of Environmental Conservation | Sep 1 – Nov 30 | Sep 1 – Dec 31 | Sep 16 – Mar 31 | 3 yr | draft |
| OH | Ohio | Ohio Department of Natural Resources | Sep 1 – Dec 31 | Sep 1 – Mar 31 | Sep 16 – Mar 31 | 5 yr | draft |
| PA | Pennsylvania | Pennsylvania Department of Conservation and Natural Resources | Sep 1 – Nov 30 | Sep 1 – Mar 31 | Sep 1 – Mar 31 | 5 yr | draft |
| TN | Tennessee | Tennessee Department of Environment & Conservation | Sep 1 – Dec 31 | Sep 1 – Mar 31 | Sep 15 – Mar 31 | 3 yr | draft |
| VA | Virginia | Virginia Department of Agriculture and Consumer Services | Sep 1 – Dec 31 | Sep 1 – Jan 14 | Sep 15 – Mar 31 | 5 yr | draft |
| VT | Vermont | Vermont Agency of Agriculture, Food & Markets | Sep 1 – Oct 31 | Sep 1 – Mar 31 | Sep 1 – Mar 31 | 5 yr | draft |
| WI | Wisconsin | Wisconsin Department of Natural Resources | Sep 1 – Nov 1 | Sep 1 – Mar 31 | Sep 1 – Mar 31 | 3 yr | draft |
| WV | West Virginia | West Virginia Division of Forestry | Sep 1 – Nov 30 | Sep 1 – Mar 31 | Sep 1 – Mar 31 | 10 yr | draft |

> [!IMPORTANT]
> Every state file is currently a **draft**: compiled from agency pages, statutes and administrative code, cited in the file, but not yet confirmed by the state program. Sangbook shows this on every purchase, and season checks stay overridable (with a written reason) until a state marks its file *verified*. Always confirm dates with your state's ginseng program.

<p align="center">
  <img src="docs/images/rules.png" alt="Settings → State rules: the rules in use, their sources, and all 19 export states" width="80%">
</p>

**For state ginseng coordinators.** Correcting your state takes one pull request or one file: edit `rules/states/XX.json` (your editor validates it against [`rules/schema/state-rules.schema.json`](rules/schema/state-rules.schema.json)), raise the `version`, and set `verification.status` to `verified` with your name in `reviewed_by`. Dealers can install a corrected file straight into the app (*Settings → State rules → Install rules file*); Sangbook validates it and uses it only if its version is newer. Form layouts in [`rules/forms`](rules/forms) can be moved to line up with official stock. See [`docs/state-coordinators.md`](docs/state-coordinators.md).

## Security and privacy

- **Encrypted at rest.** The ledger is a SQLite database encrypted with SQLCipher (AES-256). Its random 256-bit key is stored only wrapped: once under your passphrase (Argon2id, 64 MiB, 3 passes → XChaCha20-Poly1305) and once under the printed recovery key. Changing the passphrase re-wraps the key without re-encrypting years of records.
- **On your computer only.** Nothing leaves the machine except texted receipts you send, through your own Twilio account. There is no account, telemetry or cloud service.
- **Tamper-evident.** Purchase records are protected by database triggers against deletion and editing, and every change is written to an append-only, hash-chained audit log you can verify in *Settings → Audit log*. Receipts carry an HMAC verification code that only your ledger can reproduce.
- **Locked when idle**, and backups are encrypted files that only your passphrase or recovery key can open.

Report security problems privately as described in [SECURITY.md](SECURITY.md).

## How it is built

```mermaid
flowchart LR
  subgraph Desktop["Sangbook desktop app (Tauri 2)"]
    UI["React + TypeScript UI"] -- "invoke('call', cmd, args)" --> Shell["Tauri shell<br/>dialogs · print · open"]
    Shell --> Core
  end
  subgraph Core["sangbook-core (Rust)"]
    API["Command dispatcher"] --> Rules["State rules engine<br/>rules/*.json"]
    API --> Checks["Compliance checks"]
    API --> DB[("Encrypted ledger<br/>SQLCipher")]
    API --> PDF["Forms, packets, reports<br/>PDF + CSV"]
    API --> HW["ID barcode (AAMVA)<br/>Serial scale"]
    API --> Outbox["SMS outbox"]
  end
  CLI["sangbook CLI<br/>rules validate · bridge"] --> API
  Browser["Browser (dev & e2e)"] -- "HTTP /api" --> CLI
```

| Path | What lives there | License |
|---|---|---|
| [`crates/sangbook-core`](crates/sangbook-core) | Domain logic: ledger, rules engine, checks, AAMVA parser, scale protocols, PDF writer, reports | GPL-3.0-or-later |
| [`crates/sangbook-cli`](crates/sangbook-cli) | `sangbook` CLI: validate rules, parse scans and scale output, run the developer bridge | GPL-3.0-or-later |
| [`src-tauri`](src-tauri) | The desktop shell | GPL-3.0-or-later |
| [`src`](src) | The interface (React, TypeScript) | GPL-3.0-or-later |
| [`rules`](rules) | State rules, form layouts and their JSON Schemas | Apache-2.0 |

More in [`docs/architecture.md`](docs/architecture.md).

## Development

You need Rust 1.82+, Node.js 20+ and, on Linux, the [Tauri system packages](https://tauri.app/start/prerequisites/) (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`, `libayatana-appindicator3-dev`, `libudev-dev`). The encrypted SQLite build compiles OpenSSL from source, so it also needs Perl (and NASM on Windows).

```bash
npm ci
```

```bash
npm run tauri dev
```

To work on the interface in a plain browser against a demo ledger (passphrase `ginseng demo`):

```bash
npm run dev:browser
```

Checks that CI runs:

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
```

```bash
cargo test
```

```bash
npm run typecheck && npm test && npm run build
```

```bash
npm run rules:validate
```

```bash
cargo build -p sangbook-cli && SANGBOOK_BIN=target/debug/sangbook npm run test:e2e
```

Regenerate the README images with `npm run screenshots`. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Versioning, builds and releases

- **The app** follows [Semantic Versioning](https://semver.org). The version lives in `package.json` and `Cargo.toml` and is kept in step by `node scripts/version.mjs set X.Y.Z`; CI fails if they disagree.
- **State rules** use CalVer (`YYYY.MM.PATCH`) per file, so a state's correction ships without an app release.
- **Build numbers.** Release builds carry the CI run number and commit, shown in *Settings → About* and `sangbook version`, for example `1.0.0+build.42.1a2b3c4d5e`.
- **Releases** are cut by pushing a tag `vX.Y.Z` that matches the version and has a section in [CHANGELOG.md](CHANGELOG.md). The [release workflow](.github/workflows/release.yml) builds and attaches the Windows, macOS and Linux installers, the CLI, the rules bundle and checksums, then publishes the release with the changelog entry as its notes. See [docs/RELEASING.md](docs/RELEASING.md).

## Limitations and roadmap

- State rules are drafts until each state program confirms them (see above).
- Dealer-to-dealer purchases of uncertified roots (Kentucky's transaction form) are recorded as notes for now.
- Indiana dealers file through the state's online portal; Sangbook keeps the ledger and reports but does not submit to the portal.
- Installers are not yet code-signed or notarized.
- Planned: multi-station buying tables on a local network, a camera-based ID reader, Spanish translation, and per-state annual report layouts.

## License

The Sangbook application is free software under the [GNU General Public License v3.0 or later](LICENSE). The state rules, form layouts and schemas in [`rules/`](rules) are licensed under the [Apache License 2.0](rules/LICENSE) so that state programs can adopt and redistribute them freely.

Sangbook helps dealers keep records. It is not legal advice and is not produced by, or affiliated with, any state agency or the U.S. Fish and Wildlife Service. All names, ID numbers and phone numbers in the screenshots and demo ledger are fictional.
