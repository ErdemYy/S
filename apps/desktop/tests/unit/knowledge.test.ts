// Phase 08 — safe Markdown for notes (node --test). The parser has no HTML node type, so raw HTML can only ever be
// text; dangerous link protocols never become links. Synthetic inputs only.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parse, inline, MAX_BLOCKS, type Block, type Inline } from "../../src/knowledge/markdown.ts";

const flat = (xs: Inline[]): string => xs.map((x) => (typeof x === "string" ? x : x.t === "b" ? flat(x.inl) : x.t === "wiki" ? x.title : x.text)).join("");
const kinds = (bs: Block[]) => bs.map((b) => b.t);

test("raw HTML and script stay literal text", () => {
  const src = `<script>alert(1)</script>\n<img src=x onerror=alert(1)>\n<a href="javascript:alert(1)">x</a>`;
  const b = parse(src);
  assert.deepEqual(kinds(b), ["p"]);
  const p = b[0] as Extract<Block, { t: "p" }>;
  assert.ok(p.inl.every((x) => typeof x === "string"), "only text nodes");
  assert.ok(flat(p.inl).includes("<script>alert(1)</script>"));
});

test("only http/https/mailto become (non-navigable) links", () => {
  for (const bad of ["javascript:alert(1)", "JaVaScRiPt:alert(1)", "data:text/html,x", "file:///C:/Windows/win.ini", "vbscript:x", "ms-settings:privacy", "\\\\server\\share"]) {
    const r = inline(`[click](${bad})`);
    assert.ok(r.every((x) => typeof x === "string"), bad);
  }
  for (const ok of ["https://example.com/a", "http://localhost:1", "mailto:someone@example.com"]) {
    const r = inline(`[x](${ok})`);
    assert.deepEqual(r, [{ t: "link", text: "x", url: ok }]);
  }
});

test("structure: headings, lists, quotes, code, wiki links, emphasis", () => {
  const b = parse("# Başlık\n\nmetin **kalın** ve *eğik* `kod`\n- a\n- [[Plan]]\n1. bir\n> alıntı\n```\n<b>kod</b>\n```");
  assert.deepEqual(kinds(b), ["h", "p", "ul", "ol", "quote", "code"]);
  assert.equal((b[5] as Extract<Block, { t: "code" }>).text, "<b>kod</b>");
  const ul = b[2] as Extract<Block, { t: "ul" }>;
  assert.deepEqual(ul.items[1], [{ t: "wiki", title: "Plan" }]);
  const p = b[1] as Extract<Block, { t: "p" }>;
  assert.ok(p.inl.some((x) => typeof x !== "string" && x.t === "b") && p.inl.some((x) => typeof x !== "string" && x.t === "code"));
});

test("bounded and never stalls on odd input", () => {
  assert.equal(parse("x\n\n".repeat(MAX_BLOCKS + 50)).length, MAX_BLOCKS);
  for (const odd of ["####", "#", "```", ">", "-", "1.", "**", "[[", "]](", "\r\n\r\n", "\u0000"]) parse(odd.repeat(50));
  assert.ok(parse("**".repeat(5000)).length >= 1);
});
