// Phase 03S — security regression tests for the frontend's output encoding and input hygiene (node --test).
// Synthetic inputs only. DOM-level behaviour in the real WebView (no injected elements, CSP, navigation guard)
// is covered by tests/qa-security.mjs against the release S.exe with an isolated data directory.
import { test } from "node:test";
import assert from "node:assert/strict";
import { esc, html, raw } from "../../src/core/dom.ts";
import { isSafeId, num, oneOf, safeHref, sanitizeAutomationDefs } from "../../src/core/safe.ts";

const PAYLOADS = [
  `"><img src=x onerror=alert(1)>`,
  `'><svg onload=alert(1)>`,
  `</textarea><script>alert(1)</script>`,
  `<a href="javascript:alert(1)">x</a>`,
  "`${alert(1)}`",
  `&lt;already-escaped&gt;`,
];

test("esc(): HTML metacharacters become text, in element and quoted-attribute context", () => {
  assert.equal(esc(`<b a="1" b='2'>&</b>`), "&lt;b a=&quot;1&quot; b=&#39;2&#39;&gt;&amp;&lt;/b&gt;");
  for (const p of PAYLOADS) {
    const e = esc(p);
    assert.ok(!/[<>"']/.test(e), `no raw metacharacter survives: ${e}`);
    assert.ok(!/&(?!amp;|lt;|gt;|quot;|#39;)/.test(e), `every & is an entity: ${e}`);
  }
  assert.equal(esc(null), ""); assert.equal(esc(undefined), ""); assert.equal(esc(42), "42");
});

test("esc(): harmless text and Turkish characters are unchanged", () => {
  for (const s of ["Proje Çalışması", "ğüşöçı İĞÜŞÖÇ", "Docker · 3 kapsayıcı", "C: sürücüsü %82", "a-b_c.d:e"]) assert.equal(esc(s), s);
});

test("html``: interpolations are escaped unless explicitly raw()", () => {
  const name = `<img src=x onerror=alert(1)> Şirket`;
  assert.equal(html`<b title="${name}">${name}</b>`.value, `<b title="&lt;img src=x onerror=alert(1)&gt; Şirket">&lt;img src=x onerror=alert(1)&gt; Şirket</b>`);
  assert.equal(html`<i>${raw("<em>ok</em>")}</i>`.value, "<i><em>ok</em></i>");
  assert.equal(html`<ul>${["<a>", "b"]}</ul>`.value, "<ul>&lt;a&gt;b</ul>");
});

test("isSafeId(): accepts real ids, rejects markup, whitespace, quotes and oversize values", () => {
  for (const ok of ["home", "n12", "e-n1-n2-0", "dev-startup-123456", "t.manual", "a:b", "A1"]) assert.ok(isSafeId(ok), ok);
  for (const bad of ["", " ", "a b", "-lead", ".x", ...PAYLOADS, "x".repeat(97), "ş", 12, null, undefined, {}]) assert.ok(!isSafeId(bad), String(bad));
});

test("oneOf(): DOM/stored enum values outside the list fall back", () => {
  const S = ["available", "loading", "error"] as const;
  assert.equal(oneOf("loading", S, "available"), "loading");
  for (const bad of [`error" onmouseover="x`, "constructor", "__proto__", "", 1, null]) assert.equal(oneOf(bad, S, "available"), "available");
});

test("num(): only finite numbers reach style/SVG attributes", () => {
  assert.equal(num(42), 42); assert.equal(num(-3.5), -3.5); assert.equal(num("12"), 12);
  for (const bad of [`0px);background:url(x)`, `1" onmouseover="x`, NaN, Infinity, -Infinity, undefined, {}, "abc"]) assert.equal(num(bad), 0, String(bad));
  assert.equal(num("x", 7), 7);
});

test("safeHref(): only in-app routes (and https: when allowed); other protocols are refused", () => {
  assert.equal(safeHref("#/projects/afet360"), "#/projects/afet360");
  assert.equal(safeHref("  #/system/services/docker  "), "#/system/services/docker");
  for (const bad of ["javascript:alert(1)", " JaVaScRiPt:alert(1)", "java\tscript:alert(1)", "data:text/html,<p>x", "vbscript:msgbox(1)", "file:///C:/Windows/win.ini",
    "http://example.com", "https://example.com", "//example.com", "/etc/passwd", "projects", `#/x" onclick="a`, "#/x<y", "#/a b", "", null, 3]) {
    assert.equal(safeHref(bad), null, String(bad));
  }
  assert.equal(safeHref("https://github.com/ErdemYy/S", { external: true }), "https://github.com/ErdemYy/S");
  for (const bad of ["http://example.com", "javascript:alert(1)", "https://user:pw@example.com/", "ftp://x"]) assert.equal(safeHref(bad, { external: true }), null, bad);
});

test("sanitizeAutomationDefs(): stored definitions are re-validated", () => {
  const specs = ["t.manual", "a.notify"], tpls = ["dev-startup"];
  const node = (id: unknown, spec = "t.manual") => ({ id, spec, x: 0, y: 0, params: {} });
  const out = sanitizeAutomationDefs([
    { id: `"><img src=x id=pwn>`, name: "x", desc: "", nodes: [node("n1")], edges: [], enabled: true, updated: 1 }, // bad def id → dropped
    { id: "bad-node", name: "x", desc: "", nodes: [node(`n1"><svg id=pwn>`)], edges: [], enabled: true, updated: 1 }, // bad node id → dropped
    { id: "bad-spec", name: "x", desc: "", nodes: [node("n1", "x.shell")], edges: [], enabled: true, updated: 1 }, // unknown spec → dropped
    {
      id: "ok-1", name: `<img src=x> Şirket İşleri ğüöç ${"y".repeat(300)}`, desc: `"><b>`, template: `dev-startup"`,
      nodes: [{ id: "n1", spec: "a.notify", x: 10, y: 20, params: { text: `<script>${"z".repeat(200)}`, n: 5, bad: { a: 1 }, "k<": "v", inf: Infinity } }, node("n2")],
      edges: [{ id: "e1", from: "n1", to: "n2" }, { id: `e"><i>`, from: "n1", to: "n2" }, { id: "e3", from: "n1", to: "ghost" }],
      enabled: "yes", updated: "soon",
    },
    "junk", null, 7,
  ], specs, tpls);
  assert.equal(out.length, 1);
  const d = out[0];
  assert.equal(d.id, "ok-1");
  assert.ok(d.name.startsWith("<img src=x> Şirket İşleri ğüöç"), "text is kept verbatim (escaped at render), Turkish intact");
  assert.equal(d.name.length, 120);
  assert.equal(d.template, undefined, "unknown template dropped");
  assert.deepEqual(d.edges, [{ id: "e1", from: "n1", to: "n2" }], "unsafe and dangling edges dropped");
  assert.deepEqual(Object.keys(d.nodes[0].params).sort(), ["n", "text"]);
  assert.equal((d.nodes[0].params.text as string).length, 80);
  assert.equal(d.enabled, false); assert.equal(d.updated, 0);
  assert.deepEqual(sanitizeAutomationDefs({ not: "an array" }, specs, tpls), []);
});
