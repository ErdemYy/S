// Phase 27 — the Note Studio editor: one CodeMirror 6 view over the Markdown text itself (ADR-0039). The text IS the
// document, so switching between "formatted" and "source" never converts anything and cannot lose a character.
// "Formatted" only styles the text and hides Markdown marks outside the line being edited (viewport only). Slash
// commands insert Markdown; nothing here runs code, opens a link or reaches the network. Loaded with Note Studio only.
import { EditorState, Compartment, type Extension, type Range, RangeSetBuilder, StateEffect } from "@codemirror/state";
import { EditorView, keymap, drawSelection, Decoration, type DecorationSet, ViewPlugin, type ViewUpdate, WidgetType, highlightSpecialChars, placeholder as cmPlaceholder } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { syntaxTree, syntaxHighlighting, HighlightStyle, LanguageDescription, StreamLanguage, type StreamParser, indentOnInput } from "@codemirror/language";
import { search, searchKeymap, highlightSelectionMatches } from "@codemirror/search";
import { autocompletion, type CompletionContext, type CompletionResult, completionKeymap } from "@codemirror/autocomplete";
import { markdown, markdownLanguage, insertNewlineContinueMarkup, deleteMarkupBackward } from "@codemirror/lang-markdown";
import { tags as tg } from "@lezer/highlight";

/** Code block languages, each loaded when a block of that language is on screen (never all at once). */
const legacy = (name: string, alias: string[], load: () => Promise<StreamParser<unknown>>) =>
  LanguageDescription.of({ name, alias, load: async () => StreamLanguage.define(await load()) as never });
export const CODE_LANGS: LanguageDescription[] = [
  legacy("JavaScript", ["js", "javascript", "jsx", "mjs"], () => import("@codemirror/legacy-modes/mode/javascript").then((m) => m.javascript as StreamParser<unknown>)),
  legacy("TypeScript", ["ts", "typescript", "tsx"], () => import("@codemirror/legacy-modes/mode/javascript").then((m) => m.typescript as StreamParser<unknown>)),
  legacy("JSON", ["json", "jsonc"], () => import("@codemirror/legacy-modes/mode/javascript").then((m) => m.json as StreamParser<unknown>)),
  legacy("Python", ["py", "python"], () => import("@codemirror/legacy-modes/mode/python").then((m) => m.python as StreamParser<unknown>)),
  legacy("Rust", ["rs", "rust"], () => import("@codemirror/legacy-modes/mode/rust").then((m) => m.rust as StreamParser<unknown>)),
  legacy("C#", ["cs", "csharp", "c#"], () => import("@codemirror/legacy-modes/mode/clike").then((m) => m.csharp as StreamParser<unknown>)),
  legacy("Java", ["java"], () => import("@codemirror/legacy-modes/mode/clike").then((m) => m.java as StreamParser<unknown>)),
  legacy("C++", ["cpp", "c++", "c", "h"], () => import("@codemirror/legacy-modes/mode/clike").then((m) => m.cpp as StreamParser<unknown>)),
  legacy("Kotlin", ["kt", "kotlin"], () => import("@codemirror/legacy-modes/mode/clike").then((m) => m.kotlin as StreamParser<unknown>)),
  legacy("Go", ["go"], () => import("@codemirror/legacy-modes/mode/go").then((m) => m.go as StreamParser<unknown>)),
  legacy("SQL", ["sql"], () => import("@codemirror/legacy-modes/mode/sql").then((m) => m.standardSQL as StreamParser<unknown>)),
  legacy("Shell", ["sh", "bash", "shell", "zsh"], () => import("@codemirror/legacy-modes/mode/shell").then((m) => m.shell as StreamParser<unknown>)),
  legacy("PowerShell", ["ps1", "powershell", "pwsh"], () => import("@codemirror/legacy-modes/mode/powershell").then((m) => m.powerShell as StreamParser<unknown>)),
  legacy("YAML", ["yaml", "yml"], () => import("@codemirror/legacy-modes/mode/yaml").then((m) => m.yaml as StreamParser<unknown>)),
  legacy("TOML", ["toml"], () => import("@codemirror/legacy-modes/mode/toml").then((m) => m.toml as StreamParser<unknown>)),
  legacy("CSS", ["css", "scss"], () => import("@codemirror/legacy-modes/mode/css").then((m) => m.css as StreamParser<unknown>)),
  legacy("HTML", ["html", "xml", "svg"], () => import("@codemirror/legacy-modes/mode/xml").then((m) => m.html as StreamParser<unknown>)),
];

// Colours come from design tokens (CSS variables): the same in both themes' own palettes.
const style = HighlightStyle.define([
  { tag: tg.heading1, class: "nt-h nt-h1" }, { tag: tg.heading2, class: "nt-h nt-h2" }, { tag: tg.heading3, class: "nt-h nt-h3" },
  { tag: [tg.heading4, tg.heading5, tg.heading6], class: "nt-h nt-h4" },
  { tag: tg.strong, class: "nt-b" }, { tag: tg.emphasis, class: "nt-i" }, { tag: tg.strikethrough, class: "nt-s" },
  { tag: tg.monospace, class: "nt-code" }, { tag: [tg.link, tg.url], class: "nt-link" }, { tag: tg.quote, class: "nt-quote" },
  { tag: [tg.processingInstruction, tg.meta, tg.contentSeparator], class: "nt-mark" },
  { tag: [tg.keyword, tg.controlKeyword, tg.operatorKeyword], class: "tk-kw" }, { tag: [tg.string, tg.special(tg.string)], class: "tk-str" },
  { tag: [tg.number, tg.bool, tg.null, tg.atom], class: "tk-num" }, { tag: [tg.comment, tg.lineComment, tg.blockComment], class: "tk-com" },
  { tag: [tg.function(tg.variableName), tg.definition(tg.variableName)], class: "tk-fn" }, { tag: [tg.typeName, tg.className], class: "tk-type" },
]);

// ── formatted mode: hide marks off the edited line, checkbox widgets, heading lines ──
class Box extends WidgetType {
  constructor(readonly on: boolean, readonly at: number) { super(); }
  override eq(o: Box) { return o.on === this.on && o.at === this.at; }
  toDOM(view: EditorView) {
    const b = document.createElement("input"); b.type = "checkbox"; b.checked = this.on; b.className = "nt-box";
    b.setAttribute("aria-label", this.on ? "☑" : "☐");
    b.addEventListener("mousedown", (e) => e.preventDefault());
    b.addEventListener("click", () => { view.dispatch({ changes: { from: this.at + 1, to: this.at + 2, insert: this.on ? " " : "x" }, userEvent: "input.toggle" }); });
    return b;
  }
  override ignoreEvent() { return false; }
}
const HIDE = new Set(["HeaderMark", "EmphasisMark", "CodeMark", "StrikethroughMark", "QuoteMark", "LinkMark", "URL", "CodeInfo"]);
const hidden = Decoration.replace({});
function decorate(view: EditorView): DecorationSet {
  const out: Range<Decoration>[] = [];
  const sel = view.state.selection.main; const doc = view.state.doc;
  const active = (from: number, to: number) => { const a = doc.lineAt(from).number, b = doc.lineAt(to).number; const s = doc.lineAt(sel.from).number, e = doc.lineAt(sel.to).number; return a <= e && b >= s; };
  for (const { from, to } of view.visibleRanges) {
    syntaxTree(view.state).iterate({ from, to, enter: (n) => {
      const name = n.type.name;
      if (/^ATXHeading[1-6]$/.test(name)) out.push(Decoration.line({ class: `nt-hl nt-hl${name.slice(-1)}` }).range(doc.lineAt(n.from).from));
      if (name === "FencedCode" || name === "CodeBlock") { for (let l = doc.lineAt(n.from).number; l <= doc.lineAt(n.to).number; l++) out.push(Decoration.line({ class: "nt-cl" }).range(doc.line(l).from)); }
      if (name === "Blockquote") { for (let l = doc.lineAt(n.from).number; l <= doc.lineAt(n.to).number; l++) out.push(Decoration.line({ class: "nt-ql" }).range(doc.line(l).from)); }
      if (name === "TaskMarker" && !active(n.from, n.to)) { const on = /x/i.test(doc.sliceString(n.from, n.to)); out.push(Decoration.replace({ widget: new Box(on, n.from) }).range(n.from, n.to)); return; }
      if (name === "URL" && n.node.parent?.name !== "Link" && n.node.parent?.name !== "Image") return; // a bare address stays visible
      if (HIDE.has(name) && n.to > n.from && !active(n.from, n.to)) {
        // a code fence keeps its line (only inline marks and heading marks go)
        if (name === "CodeMark" && n.node.parent?.name === "FencedCode") return;
        if (name === "CodeInfo") return;
        let end = n.to; if (name === "HeaderMark" && doc.sliceString(end, end + 1) === " ") end++;
        out.push(hidden.range(n.from, end));
      }
    } });
  }
  return Decoration.set(out, true);
}
const formatted = ViewPlugin.fromClass(class {
  decorations: DecorationSet;
  constructor(v: EditorView) { this.decorations = decorate(v); }
  update(u: ViewUpdate) { if (u.docChanged || u.viewportChanged || u.selectionSet || syntaxTree(u.startState) !== syntaxTree(u.state)) this.decorations = decorate(u.view); }
}, { decorations: (v) => v.decorations });
/** `[[…]]` stays visible in both modes; it is coloured as a link. */
const wikiMark = Decoration.mark({ class: "nt-wiki" });
const wiki = ViewPlugin.fromClass(class {
  decorations: DecorationSet;
  constructor(v: EditorView) { this.decorations = this.build(v); }
  update(u: ViewUpdate) { if (u.docChanged || u.viewportChanged) this.decorations = this.build(u.view); }
  build(v: EditorView) {
    const b = new RangeSetBuilder<Decoration>();
    for (const { from, to } of v.visibleRanges) { const text = v.state.doc.sliceString(from, to); const re = /\[\[[^\]\n]{1,200}\]\]/g; let m; while ((m = re.exec(text))) b.add(from + m.index, from + m.index + m[0].length, wikiMark); }
    return b.finish();
  }
}, { decorations: (v) => v.decorations });

// ── formatting commands (the toolbar, shortcuts and slash menu use the same) ──
export function wrap(v: EditorView, mark: string, empty = "") {
  const r = v.state.selection.main; const text = v.state.sliceDoc(r.from, r.to) || empty;
  const done = text.startsWith(mark) && text.endsWith(mark) && text.length >= mark.length * 2;
  const insert = done ? text.slice(mark.length, -mark.length) : `${mark}${text}${mark}`;
  v.dispatch({ changes: { from: r.from, to: r.to, insert }, selection: { anchor: r.from + (done ? 0 : mark.length), head: r.from + insert.length - (done ? 0 : mark.length) }, userEvent: "input.format" });
  v.focus(); return true;
}
/** Put `prefix` at the start of every selected line (again = take it away). */
export function linePrefix(v: EditorView, prefix: string | ((i: number) => string)) {
  const s = v.state; const r = s.selection.main; const a = s.doc.lineAt(r.from).number, b = s.doc.lineAt(r.to).number;
  const changes = []; let off = true;
  for (let n = a; n <= b; n++) { const p = typeof prefix === "string" ? prefix : prefix(n - a); if (!s.doc.line(n).text.startsWith(p)) off = false; }
  for (let n = a; n <= b; n++) { const l = s.doc.line(n); const p = typeof prefix === "string" ? prefix : prefix(n - a);
    const head = /^(#{1,6} |> |- \[[ xX]\] |[-*+] |\d+\. )/.exec(l.text)?.[0] ?? "";
    changes.push(off ? { from: l.from, to: l.from + p.length, insert: "" } : { from: l.from, to: l.from + head.length, insert: p }); }
  v.dispatch({ changes, userEvent: "input.format" }); v.focus(); return true;
}
export function insertBlock(v: EditorView, text: string, cursor = text.length) {
  const r = v.state.selection.main; const line = v.state.doc.lineAt(r.from);
  const before = line.text.trim() && r.from === line.to ? "\n\n" : line.text.trim() ? "\n" : "";
  v.dispatch({ changes: { from: r.from, to: r.to, insert: before + text }, selection: { anchor: r.from + before.length + cursor }, userEvent: "input.format", scrollIntoView: true });
  v.focus(); return true;
}
export const TABLE = "| Başlık | Başlık |\n|---|---|\n|  |  |\n";
export const linkText = (v: EditorView) => { const r = v.state.selection.main; const t = v.state.sliceDoc(r.from, r.to) || "metin"; v.dispatch({ changes: { from: r.from, to: r.to, insert: `[${t}](https://)` }, selection: { anchor: r.from + t.length + 3, head: r.from + t.length + 11 }, userEvent: "input.format" }); v.focus(); return true; };

export interface Slash { id: string; label: string; detail: string; run: (v: EditorView) => void }
export interface Hooks {
  onChange: (text: string) => void;
  onSave: () => void;
  /** note titles for `[[` completion */
  titles: (text: string) => Promise<{ label: string; detail?: string }[]>;
  slash: () => Slash[];
  label: string;
  placeholder: string;
}

function slashSource(h: Hooks) {
  return (ctx: CompletionContext): CompletionResult | null => {
    const w = ctx.matchBefore(/(^|\s)\/[\p{L}\p{N}]*$/u); if (!w) return null;
    const line = ctx.state.doc.lineAt(ctx.pos);
    if (syntaxTree(ctx.state).resolveInner(ctx.pos, -1).name.includes("Code")) return null;
    const from = w.from + (w.text.startsWith("/") ? 0 : 1);
    if (from < line.from) return null;
    return { from, filter: true, options: h.slash().map((s) => ({ label: `/${s.id}`, displayLabel: s.label, detail: s.detail, apply: (v: EditorView, _c: unknown, a: number, b: number) => { v.dispatch({ changes: { from: a, to: b, insert: "" } }); s.run(v); } })) };
  };
}
function wikiSource(h: Hooks) {
  return async (ctx: CompletionContext): Promise<CompletionResult | null> => {
    const w = ctx.matchBefore(/\[\[[^\]\n|]{0,100}$/); if (!w) return null;
    const list = await h.titles(w.text.slice(2)).catch(() => []);
    return { from: w.from + 2, filter: false, options: list.map((x) => ({ label: x.label, detail: x.detail, apply: `${x.label}]]` })) };
  };
}

export interface Ed { view: EditorView; setMode: (formatted: boolean) => void; setText: (s: string) => void; destroy: () => void }
const modeSlot = new Compartment();
export const reset = StateEffect.define<null>();

export function createEditor(parent: HTMLElement, text: string, formattedOn: boolean, h: Hooks, extra: Extension[] = []): Ed {
  const keys = keymap.of([
    { key: "Mod-s", run: () => { h.onSave(); return true; }, preventDefault: true },
    { key: "Mod-b", run: (v) => wrap(v, "**") }, { key: "Mod-i", run: (v) => wrap(v, "*") },
    { key: "Mod-k", run: (v) => linkText(v), preventDefault: true }, { key: "Mod-e", run: (v) => wrap(v, "`") },
    { key: "Mod-Shift-x", run: (v) => wrap(v, "~~") },
    { key: "Enter", run: insertNewlineContinueMarkup }, { key: "Backspace", run: deleteMarkupBackward },
  ]);
  const state = EditorState.create({
    doc: text,
    extensions: [
      keys, history({ minDepth: 300 }), drawSelection(), highlightSpecialChars(), indentOnInput(), EditorView.lineWrapping,
      markdown({ base: markdownLanguage, codeLanguages: CODE_LANGS, addKeymap: false }),
      syntaxHighlighting(style), wiki, modeSlot.of(formattedOn ? formatted : []),
      search({ top: true }), highlightSelectionMatches(),
      autocompletion({ override: [slashSource(h), wikiSource(h)], icons: false, activateOnTyping: true, maxRenderedOptions: 20 }),
      keymap.of([...completionKeymap, ...searchKeymap, ...historyKeymap, indentWithTab, ...defaultKeymap]),
      cmPlaceholder(h.placeholder),
      EditorView.contentAttributes.of({ "aria-label": h.label, "aria-multiline": "true", spellcheck: "true", lang: document.documentElement.lang || "tr", autocorrect: "off", autocapitalize: "sentences" }),
      EditorView.updateListener.of((u) => { if (u.docChanged && !u.transactions.some((t) => t.effects.some((e) => e.is(reset)))) h.onChange(u.state.doc.toString()); }),
      ...extra,
    ],
  });
  const view = new EditorView({ state, parent });
  return {
    view,
    setMode: (on) => view.dispatch({ effects: modeSlot.reconfigure(on ? formatted : []) }),
    setText: (s) => view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: s }, effects: reset.of(null) }),
    destroy: () => view.destroy(),
  };
}
