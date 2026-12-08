// Rule-based secret scan without a third-party binary: every blob ever committed on any local ref plus the files git
// would commit now. Prints rule, place and a masked sample, never the value. Exit 1 when something is found.
// usage: node scripts/secret-scan.mjs [--worktree]
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";

const git = (...a) => execFileSync("git", a, { maxBuffer: 1 << 30 });
const RULES = [
  ["private key", /-----BEGIN (?:RSA |EC |OPENSSH |DSA |PGP |ENCRYPTED )?PRIVATE KEY(?: BLOCK)?-----\s*[A-Za-z0-9+/=]{40}/g],
  ["github token", /\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{60,})\b/g],
  ["openai / anthropic key", /\bsk-(?:ant-|proj-|svcacct-)?[A-Za-z0-9_-]{32,}\b/g],
  ["google api key", /\bAIza[A-Za-z0-9_-]{35}\b/g],
  ["aws access key", /\b(?:AKIA|ASIA)[A-Z0-9]{16}\b/g],
  ["slack token", /\bxox[abposr]-[A-Za-z0-9-]{20,}\b/g],
  ["tailscale key", /\btskey-[a-z]+-[A-Za-z0-9]{8,}-[A-Za-z0-9]{16,}\b/g],
  ["hugging face token", /\bhf_[A-Za-z0-9]{30,}\b/g],
  ["jwt", /\beyJ[A-Za-z0-9_-]{15,}\.eyJ[A-Za-z0-9_-]{15,}\.[A-Za-z0-9_-]{20,}\b/g],
  ["url with password", /\b[a-z][a-z0-9+.-]{2,12}:\/\/[^\s/:@"'`<>{}$]{2,}:[^\s/@"'`<>{}$]{6,}@[a-z0-9.-]+/gi],
  ["personal path", /C:[\\/]{1,4}Users[\\/]{1,4}(?!(?:you|user|test|name|<|\.\.\.|…|\*|%|\$|x\b|Public|Default|me\b|someone|demo|dev\b|qa))[A-Za-z0-9._-]{2,}/gi],
];
// obviously synthetic values used by the tests and the redaction rules
const FAKE = /fake|example|test|dummy|sample|placeholder|redact|0123456789|123456|abcdef|aaaa|xxxx/i;

const hits = new Map();
function scan(text, place) {
  for (const [name, re] of RULES) for (const m of text.matchAll(re)) {
    const v = m[0];
    if (name !== "personal path" && FAKE.test(v)) continue;
    const key = `${name}\0${v}`;
    if (!hits.has(key)) hits.set(key, { name, sample: `${v.slice(0, 9)}… (${v.length})`, places: new Set() });
    hits.get(key).places.add(place);
  }
}
const isText = (b) => b.length < 8 << 20 && !b.subarray(0, 8000).includes(0);

let files = 0, blobs = 0;
for (const f of git("ls-files", "-z", "--cached", "--others", "--exclude-standard").toString().split("\0").filter(Boolean)) {
  let b; try { b = readFileSync(f); } catch { continue; }
  if (isText(b)) { scan(b.toString("utf8"), f); files++; }
}
if (!process.argv.includes("--worktree")) {
  const names = new Map();
  for (const l of git("rev-list", "--objects", "--all").toString().split("\n")) { const i = l.indexOf(" "); if (i > 0) names.set(l.slice(0, i), l.slice(i + 1)); }
  const out = spawnSync("git", ["cat-file", "--batch"], { input: [...names.keys()].join("\n") + "\n", maxBuffer: 2 ** 31 - 1 });
  if (out.status !== 0) { console.error("git cat-file failed"); process.exit(2); }
  const b = out.stdout;
  for (let p = 0; p < b.length;) {
    const e = b.indexOf(10, p); const [id, type, size] = b.subarray(p, e).toString().split(" "); const n = Number(size);
    if (!Number.isInteger(n)) { p = e + 1; continue; }
    const body = b.subarray(e + 1, e + 1 + n); p = e + 2 + n;
    if (type === "blob" && isText(body)) { scan(body.toString("utf8"), `${names.get(id)}@${id.slice(0, 8)}`); blobs++; }
  }
}
console.log(`scanned ${files} files, ${blobs} historical blobs, ${RULES.length} rules`);
for (const h of hits.values()) console.log(`FOUND ${h.name}: ${h.sample} in ${[...h.places].slice(0, 4).join(", ")}${h.places.size > 4 ? ` +${h.places.size - 4}` : ""}`);
if (hits.size) process.exit(1);
console.log("no secrets found");
