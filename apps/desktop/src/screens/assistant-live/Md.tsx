// Model text → React elements. Uses the Knowledge engine's safe Markdown AST (text nodes only, never innerHTML)
// plus simple pipe tables. Raw HTML stays literal text; code blocks are shown (and can be copied), never run;
// links show their address and are not navigable (S never fetches a URL a model wrote).
import type { ReactNode } from "react";
import { parse, type Inline } from "../../knowledge/markdown";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";

function inl(list: Inline[]): ReactNode[] {
  return list.map((x, k) => {
    if (typeof x === "string") return x;
    switch (x.t) {
      case "code": return <code key={k}>{x.text}</code>;
      case "wiki": return `[[${x.title}]]`;
      case "link": return <span key={k} className="asl-ext" title={x.url}>{x.text} <small className="muted">({x.url})</small></span>;
      case "b": return <strong key={k}>{inl(x.inl)}</strong>;
      case "i": return <em key={k}>{x.text}</em>;
    }
  });
}

const cells = (line: string) => line.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());
const isSep = (line: string) => /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(line);

type Seg = { kind: "md"; text: string } | { kind: "table"; head: string[]; rows: string[][] };
function segments(text: string): Seg[] {
  const lines = text.split("\n"); const out: Seg[] = []; let md: string[] = []; let inCode = false;
  const flush = () => { if (md.length) out.push({ kind: "md", text: md.join("\n") }); md = []; };
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    if (/^\s*```/.test(l)) inCode = !inCode;
    if (!inCode && l.trim().startsWith("|") && i + 1 < lines.length && isSep(lines[i + 1])) {
      flush();
      const head = cells(l).slice(0, 12); const rows: string[][] = []; i += 2;
      while (i < lines.length && lines[i].trim().startsWith("|") && rows.length < 200) { rows.push(cells(lines[i]).slice(0, 12)); i++; }
      i--; out.push({ kind: "table", head, rows });
      continue;
    }
    md.push(l);
  }
  flush();
  return out;
}

async function copy(text: string) {
  try { await navigator.clipboard.writeText(text); toast(t("as.copied")); } catch { toast(t("asl.copyFailed")); }
}

export function Md({ text }: { text: string }) {
  return <div className="asl-md">{segments(text).map((s, n) => s.kind === "table"
    ? <div key={n} className="asl-table"><table><thead><tr>{s.head.map((h, k) => <th key={k} scope="col">{h}</th>)}</tr></thead>
        <tbody>{s.rows.map((r, j) => <tr key={j}>{s.head.map((_, k) => <td key={k}>{r[k] ?? ""}</td>)}</tr>)}</tbody></table></div>
    : parse(s.text).map((b, k) => {
      const key = `${n}-${k}`;
      switch (b.t) {
        case "code": return <figure key={key} className="as-doc asl-code"><figcaption><span>{t("asl.codeNote")}</span><button type="button" className="btn btn--ghost btn--sm" onClick={() => void copy(b.text)}>{t("as.copy")}</button></figcaption><pre><code>{b.text}</code></pre></figure>;
        case "h": return <h4 key={key}>{inl(b.inl)}</h4>;
        case "ul": return <ul key={key}>{b.items.map((it, j) => <li key={j}>{inl(it)}</li>)}</ul>;
        case "ol": return <ol key={key}>{b.items.map((it, j) => <li key={j}>{inl(it)}</li>)}</ol>;
        case "quote": return <blockquote key={key}>{inl(b.inl)}</blockquote>;
        case "p": return <p key={key}>{inl(b.inl)}</p>;
      }
    }))}</div>;
}
