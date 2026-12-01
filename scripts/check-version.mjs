// SPDX-License-Identifier: Apache-2.0
// Version consistency check (CI + release): the Cargo workspace version is the single source of truth.
// apps/desktop/package.json must match it; tauri.conf.json reads package.json; the UI reads package.json at build time.
// Usage: node scripts/check-version.mjs [expected-tag]   e.g. v0.1.0-alpha.1
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const cargo = readFileSync(join(root, "Cargo.toml"), "utf8").match(/\[workspace\.package\][^[]*?\bversion\s*=\s*"([^"]+)"/s)?.[1];
const pkg = JSON.parse(readFileSync(join(root, "apps/desktop/package.json"), "utf8")).version;
const tauri = JSON.parse(readFileSync(join(root, "apps/desktop/src-tauri/tauri.conf.json"), "utf8")).version;
const errors = [];
if (!cargo) errors.push("Cargo.toml: [workspace.package] version not found");
if (pkg !== cargo) errors.push(`apps/desktop/package.json version ${pkg} != Cargo workspace ${cargo}`);
if (tauri !== "../package.json") errors.push(`tauri.conf.json version must be "../package.json" (found ${tauri})`);
const tag = process.argv[2];
if (tag && tag !== `v${cargo}`) errors.push(`tag ${tag} != v${cargo}`);
if (errors.length) { console.error(errors.join("\n")); process.exit(1); }
console.log(`version ${cargo} consistent (Cargo workspace = package.json = tauri.conf.json${tag ? ` = ${tag}` : ""})`);
