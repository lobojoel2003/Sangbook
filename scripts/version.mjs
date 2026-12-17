#!/usr/bin/env node
// Keeps the version in step across package.json, package-lock.json, Cargo.toml
// (workspace and the sangbook-core dependency) and CHANGELOG.md.
//
//   node scripts/version.mjs check           # all files agree
//   node scripts/version.mjs check v1.2.3    # ...and match a release tag
//   node scripts/version.mjs set 1.2.3       # bump everywhere
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const file = (p) => path.join(root, p);
const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z.-]+)?$/;

function versions() {
  const pkg = JSON.parse(readFileSync(file("package.json"), "utf8")).version;
  const lock = JSON.parse(readFileSync(file("package-lock.json"), "utf8"));
  const cargo = readFileSync(file("Cargo.toml"), "utf8");
  const ws = cargo.match(/\[workspace\.package\][^[]*?\nversion = "([^"]+)"/)?.[1];
  const dep = cargo.match(/sangbook-core = \{[^}]*version = "([^"]+)"/)?.[1];
  const tauri = JSON.parse(readFileSync(file("src-tauri/tauri.conf.json"), "utf8")).version;
  return { "package.json": pkg, "package-lock.json": lock.version, "package-lock.json (root package)": lock.packages?.[""]?.version, "Cargo.toml [workspace.package]": ws, "Cargo.toml sangbook-core dependency": dep, "tauri.conf.json": tauri === "../package.json" ? pkg : tauri };
}

const [cmd, arg] = process.argv.slice(2);
if (cmd === "check") {
  const v = versions();
  const want = v["package.json"];
  let ok = SEMVER.test(want);
  for (const [k, val] of Object.entries(v)) {
    const good = val === want;
    ok &&= good;
    console.log(`${good ? "ok  " : "BAD "} ${k}: ${val}`);
  }
  const changelog = readFileSync(file("CHANGELOG.md"), "utf8");
  const hasEntry = changelog.includes(`## [${want}]`);
  console.log(`${hasEntry ? "ok  " : "BAD "} CHANGELOG.md has a [${want}] section`);
  ok &&= hasEntry;
  if (arg) {
    const tag = arg.replace(/^refs\/tags\//, "");
    const match = tag === `v${want}`;
    console.log(`${match ? "ok  " : "BAD "} tag ${tag} matches v${want}`);
    ok &&= match;
  }
  process.exit(ok ? 0 : 1);
} else if (cmd === "set" && arg && SEMVER.test(arg)) {
  const pkg = JSON.parse(readFileSync(file("package.json"), "utf8"));
  pkg.version = arg;
  writeFileSync(file("package.json"), JSON.stringify(pkg, null, 2) + "\n");
  const lock = JSON.parse(readFileSync(file("package-lock.json"), "utf8"));
  lock.version = arg;
  if (lock.packages?.[""]) lock.packages[""].version = arg;
  writeFileSync(file("package-lock.json"), JSON.stringify(lock, null, 2) + "\n");
  let cargo = readFileSync(file("Cargo.toml"), "utf8");
  cargo = cargo.replace(/(\[workspace\.package\][^[]*?\nversion = ")[^"]+(")/, `$1${arg}$2`).replace(/(sangbook-core = \{[^}]*version = ")[^"]+(")/, `$1${arg}$2`);
  writeFileSync(file("Cargo.toml"), cargo);
  console.log(`Version set to ${arg}. Add a "## [${arg}]" section to CHANGELOG.md, run cargo check to refresh Cargo.lock, then tag v${arg}.`);
} else {
  console.error("usage: node scripts/version.mjs check [vX.Y.Z] | set X.Y.Z");
  process.exit(2);
}
