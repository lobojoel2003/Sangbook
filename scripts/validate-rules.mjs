#!/usr/bin/env node
// Validates every rules/states/*.json and rules/forms/*.json against the JSON
// Schemas. `sangbook rules validate` then checks the semantics.
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const rules = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "rules");
const ajv = new Ajv2020({ allErrors: true, strict: true });
addFormats(ajv);
const load = (p) => JSON.parse(readFileSync(p, "utf8"));
const checks = [
  ["states", ajv.compile(load(path.join(rules, "schema", "state-rules.schema.json")))],
  ["forms", ajv.compile(load(path.join(rules, "schema", "form-layout.schema.json")))],
];
let failed = 0;
let count = 0;
for (const [dir, validate] of checks) {
  for (const f of readdirSync(path.join(rules, dir)).filter((n) => n.endsWith(".json")).sort()) {
    count++;
    const doc = load(path.join(rules, dir, f));
    if (validate(doc)) continue;
    failed++;
    for (const e of validate.errors ?? []) console.error(`${dir}/${f}: ${e.instancePath || "/"} ${e.message}${e.params ? ` ${JSON.stringify(e.params)}` : ""}`);
  }
}
console.log(`${count} rules files checked against the JSON Schemas, ${failed} invalid`);
process.exit(failed ? 1 : 0);
