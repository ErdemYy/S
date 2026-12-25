// Phase 27 — colouring of a code block in the reading view. Loaded only when a block with a known language is shown;
// each language's grammar is its own chunk. Produces text spans with token classes — never HTML.
import { highlightTree, classHighlighter } from "@lezer/highlight";
import type { ReactNode } from "react";
import { CODE_LANGS } from "./cm";

export async function colour(lang: string, text: string): Promise<ReactNode[] | null> {
  const d = CODE_LANGS.find((l) => l.alias.includes(lang.toLowerCase()) || l.name.toLowerCase() === lang.toLowerCase());
  if (!d) return null;
  const support = await d.load();
  const tree = support.language.parser.parse(text);
  const out: ReactNode[] = []; let pos = 0; let k = 0;
  highlightTree(tree, classHighlighter, (from, to, cls) => {
    if (from > pos) out.push(text.slice(pos, from));
    out.push(<span key={k++} className={cls.replace(/tok-/g, "tk-")}>{text.slice(from, to)}</span>);
    pos = to;
  });
  if (pos < text.length) out.push(text.slice(pos));
  return out;
}
