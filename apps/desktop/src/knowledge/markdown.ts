// Safe Markdown parsing for notes (Phase 08) → a small AST of text-only nodes. There is no HTML node type: raw HTML
// in a note stays literal text. Links keep their address only for http/https/mailto (shown, not navigable);
// any other protocol (javascript:, data:, file:, vbscript: …) is kept as plain text. Bounded block count.
export type Inline =
  | string
  | { t: "code"; text: string }
  | { t: "wiki"; title: string }
  | { t: "link"; text: string; url: string }
  | { t: "b"; inl: Inline[] }
  | { t: "i"; text: string };
export type Block =
  | { t: "h"; level: 1 | 2 | 3; inl: Inline[] }
  | { t: "p"; inl: Inline[] }
  | { t: "ul" | "ol"; items: Inline[][] }
  | { t: "quote"; inl: Inline[] }
  | { t: "code"; text: string };

export const MAX_BLOCKS = 4000;
const SAFE_URL = /^(https?:\/\/|mailto:)/i;

export function inline(s: string, depth = 0): Inline[] {
  const out: Inline[] = [];
  const re = /(`[^`\n]+`)|(\[\[[^\]\n]{1,200}\]\])|(\[[^\]\n]{1,300}\]\([^)\s]{1,600}\))|(\*\*[^*\n]+\*\*)|(\*[^*\n]+\*)/g;
  let last = 0, m: RegExpExecArray | null;
  while ((m = re.exec(s))) {
    if (m.index > last) out.push(s.slice(last, m.index));
    const tok = m[0];
    if (m[1]) out.push({ t: "code", text: tok.slice(1, -1) });
    else if (m[2]) out.push({ t: "wiki", title: tok.slice(2, -2).trim() });
    else if (m[3]) {
      const mid = tok.indexOf("](");
      const text = tok.slice(1, mid), url = tok.slice(mid + 2, -1);
      out.push(SAFE_URL.test(url) ? { t: "link", text, url } : tok);
    } else if (m[4]) out.push(depth < 2 ? { t: "b", inl: inline(tok.slice(2, -2), depth + 1) } : tok);
    else if (m[5]) out.push({ t: "i", text: tok.slice(1, -1) });
    last = m.index + tok.length;
  }
  if (last < s.length) out.push(s.slice(last));
  return out;
}

const LIST = /^\s*([-*]|\d+\.)\s+/;
const BREAK = /^(#{1,3}\s|```|>|\s*([-*]|\d+\.)\s+)/;

export function parse(text: string): Block[] {
  const lines = text.replace(/\r\n?/g, "\n").split("\n");
  const blocks: Block[] = [];
  let i = 0;
  while (i < lines.length && blocks.length < MAX_BLOCKS) {
    const l = lines[i];
    if (l.startsWith("```")) {
      const body: string[] = []; i++;
      while (i < lines.length && !lines[i].startsWith("```")) body.push(lines[i++]);
      i++; blocks.push({ t: "code", text: body.join("\n") }); continue;
    }
    const h = /^(#{1,3})\s+(.*)$/.exec(l);
    if (h) { blocks.push({ t: "h", level: h[1].length as 1 | 2 | 3, inl: inline(h[2]) }); i++; continue; }
    if (LIST.test(l)) {
      const ordered = /^\s*\d+\./.test(l); const items: Inline[][] = [];
      while (i < lines.length && LIST.test(lines[i]) && /^\s*\d+\./.test(lines[i]) === ordered) items.push(inline(lines[i++].replace(LIST, "")));
      blocks.push({ t: ordered ? "ol" : "ul", items }); continue;
    }
    if (l.startsWith(">")) {
      const q: string[] = [];
      while (i < lines.length && lines[i].startsWith(">")) q.push(lines[i++].replace(/^>\s?/, ""));
      blocks.push({ t: "quote", inl: inline(q.join(" ")) }); continue;
    }
    if (!l.trim()) { i++; continue; }
    const p: string[] = [];
    while (i < lines.length && lines[i].trim() && !BREAK.test(lines[i])) p.push(lines[i++]);
    if (!p.length) p.push(lines[i++]); // never stall on a line no rule consumed
    blocks.push({ t: "p", inl: inline(p.join(" ")) });
  }
  return blocks;
}
