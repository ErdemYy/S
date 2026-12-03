// Renders the safe Markdown AST (knowledge/markdown.ts) as React elements — text nodes only, never innerHTML.
// [[Note links]] navigate inside S; external links show their address and are not navigable from S.
import type { ReactNode } from "react";
import { parse, type Inline } from "../../knowledge/markdown";

function inl(list: Inline[], onWiki: (title: string) => void): ReactNode[] {
  return list.map((x, k) => {
    if (typeof x === "string") return x;
    switch (x.t) {
      case "code": return <code key={k}>{x.text}</code>;
      case "wiki": return <button key={k} type="button" className="linkbtn kl-wiki" onClick={() => onWiki(x.title)}>{x.title}</button>;
      case "link": return <span key={k} className="kl-ext" title={x.url}>{x.text} <small className="muted">({x.url})</small></span>;
      case "b": return <strong key={k}>{inl(x.inl, onWiki)}</strong>;
      case "i": return <em key={k}>{x.text}</em>;
    }
  });
}

export function Markdown({ text, onWiki }: { text: string; onWiki: (title: string) => void }) {
  return <div className="kl-md">{parse(text).map((b, k) => {
    switch (b.t) {
      case "code": return <pre key={k} className="kl-code"><code>{b.text}</code></pre>;
      case "h": return b.level === 1 ? <h3 key={k}>{inl(b.inl, onWiki)}</h3> : b.level === 2 ? <h4 key={k}>{inl(b.inl, onWiki)}</h4> : <h5 key={k}>{inl(b.inl, onWiki)}</h5>;
      case "ul": return <ul key={k}>{b.items.map((it, j) => <li key={j}>{inl(it, onWiki)}</li>)}</ul>;
      case "ol": return <ol key={k}>{b.items.map((it, j) => <li key={j}>{inl(it, onWiki)}</li>)}</ol>;
      case "quote": return <blockquote key={k}>{inl(b.inl, onWiki)}</blockquote>;
      case "p": return <p key={k}>{inl(b.inl, onWiki)}</p>;
    }
  })}</div>;
}
