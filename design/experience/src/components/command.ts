import { store, type HomeState } from "../core/store";
import { t, locale } from "../core/i18n";
import { router } from "../core/router";
import { $, $$, esc } from "../core/dom";
import { animate } from "../core/motion";
import { projects } from "../data/projects";
import { toast } from "./ui";

interface Cmd { id: string; group: string; icon: string; label: string; sub?: string; hint?: string; proto?: boolean; risky?: boolean; run?: () => void; keywords?: string }

const ROOMS: [string, HomeState | null][] = [["development", "development"], ["gamedev", "gamedev"], ["study", "study"], ["creative", null], ["gaming", null], ["personal", null]];
const norm = (s: string) => s.toLocaleLowerCase("tr-TR").normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/ı/g, "i");

function commands(): Cmd[] {
  const s = store.get();
  const nav: Cmd[] = [
    { id: "nav.home", group: "cmd.group.nav", icon: "home", label: t("nav.home"), hint: "G H", run: () => router.go("#/home") },
    { id: "nav.projects", group: "cmd.group.nav", icon: "projects", label: t("nav.projects"), hint: "G P", run: () => router.go("#/projects") },
    { id: "nav.workspaces", group: "cmd.group.nav", icon: "workspaces", label: t("nav.workspaces"), hint: "G W", run: () => router.go("#/workspaces") },
    { id: "nav.system", group: "cmd.group.nav", icon: "system", label: t("nav.system"), sub: t("sys.title"), hint: "G S", keywords: "hardware donanim", run: () => router.go("#/system") },
    { id: "nav.storage", group: "cmd.group.nav", icon: "storage", label: t("nav.storage"), sub: t("st.title"), hint: "G D", keywords: "disk", run: () => router.go("#/storage") },
    { id: "nav.ai", group: "cmd.group.nav", icon: "ai", label: t("nav.ai"), sub: t("ai.title"), hint: "G A", keywords: "claude codex office ofis", run: () => router.go("#/ai") },
    { id: "nav.knowledge", group: "cmd.group.nav", icon: "knowledge", label: t("nav.knowledge"), sub: t("kn.title"), hint: "G K", keywords: "notes notlar graph", run: () => router.go("#/knowledge") },
    { id: "nav.atlas", group: "cmd.group.nav", icon: "atlas", label: t("nav.atlas"), sub: t("at.title"), hint: "G T", keywords: "ecosystem ekosistem", run: () => router.go("#/atlas") },
  ];
  const intel: Cmd[] = [
    { id: "i.procs", group: "cmd.group.intel", icon: "timeline", label: t("cmd.i.procs"), sub: t("app.demoData"), run: () => router.go("#/system/processes") },
    { id: "i.docker", group: "cmd.group.intel", icon: "cube", label: t("cmd.i.docker"), sub: t("app.demoData"), run: () => router.go("#/system/docker") },
    { id: "i.explode", group: "cmd.group.intel", icon: "system", label: t("cmd.i.hardware"), sub: t("sys.hw.sampleChip"), run: () => router.go("#/system/hardware") },
    { id: "i.clean", group: "cmd.group.intel", icon: "storage", label: t("cmd.i.clean"), sub: t("st.dlgNote"), run: () => router.go("#/storage/clean") },
    { id: "i.map", group: "cmd.group.intel", icon: "storage", label: t("cmd.i.map"), run: () => router.go("#/storage/map") },
    { id: "i.office", group: "cmd.group.intel", icon: "ai", label: t("cmd.i.office"), sub: t("ai.demoScenario"), run: () => router.go("#/ai/office") },
    { id: "i.prompts", group: "cmd.group.intel", icon: "ai", label: t("ai.v.prompts"), run: () => router.go("#/ai/prompts") },
    { id: "i.atlasDocker", group: "cmd.group.intel", icon: "atlas", label: t("cmd.i.atlasPg"), run: () => router.go("#/atlas/map/c:agnobet-postgres") },
  ];
  const rooms: Cmd[] = ROOMS.map(([id, hs]) => ({
    id: `ws.${id}`, group: "cmd.group.workspaces", icon: "workspaces", label: t(`ws.${id}`), sub: t(`ws.d.${id}`), keywords: id,
    run: () => { if (hs) { store.set({ homeState: hs }); router.go("#/home"); } else router.go(`#/workspaces/${id}`); },
  }));
  const projs: Cmd[] = projects.map((p) => ({ id: `p.${p.id}`, group: "cmd.group.projects", icon: "repo", label: p.name, sub: p.tagline[s.lang], keywords: p.stack.join(" "), run: () => router.go(`#/projects/${p.id}`) }));
  const files: Cmd[] = [
    { id: "f.report", group: "cmd.group.files", icon: "file", label: "PHASE_01B_1_REPORT.md", sub: "S · docs/reports", proto: true },
    { id: "f.tokens", group: "cmd.group.files", icon: "file", label: "tokens.json", sub: "S · design/tokens", proto: true },
    { id: "f.gdd", group: "cmd.group.files", icon: "file", label: "GDD.md", sub: "Cloud Comber · docs", proto: true },
  ];
  const actions: Cmd[] = [
    { id: "a.focus", group: "cmd.group.actions", icon: "focus", label: t("cmd.a.focus"), hint: "Ctrl Shift F", run: () => { store.set({ homeState: "focus" }); router.go("#/home"); } },
    { id: "a.theme", group: "cmd.group.actions", icon: "settings", label: t("cmd.a.theme"), run: () => { const dark = matchMedia("(prefers-color-scheme: dark)").matches; const cur = s.theme === "system" ? (dark ? "dark" : "light") : s.theme; store.set({ theme: cur === "dark" ? "light" : "dark" }); } },
    { id: "a.lang", group: "cmd.group.actions", icon: "settings", label: t("cmd.a.lang"), run: () => store.set({ lang: s.lang === "tr" ? "en" : "tr" }) },
    { id: "a.motion", group: "cmd.group.actions", icon: "settings", label: t("cmd.a.motion"), run: () => store.set({ motion: s.motion === "reduced" ? "full" : "reduced" }) },
    { id: "a.dock", group: "cmd.group.actions", icon: "settings", label: t("cmd.a.dock"), run: () => store.set({ dock: { ...s.dock, position: s.dock.position === "bottom" ? "left" : "bottom" } }) },
    { id: "a.island", group: "cmd.group.actions", icon: "island", label: t("cmd.a.island"), run: () => { const order = ["idle", "workspace", "focus", "ai", "background", "warning"] as const; store.set({ island: order[(order.indexOf(s.island) + 1) % order.length] }); } },
    { id: "a.cleanup", group: "cmd.group.actions", icon: "storage", label: t("cmd.a.cleanup"), risky: true, hint: t("cmd.proto") },
  ];
  return [...nav, ...rooms, ...projs, ...intel, ...files, ...actions];
}

// ── natural language (local rules; not AI) ───────────────────────────────
function understand(text: string): Cmd | null {
  const q = norm(text); if (!q.trim()) return null;
  const all = commands();
  // whole-word match, so a one-letter project name ("S") does not match every sentence containing "s"
  const words = (x: string) => ` ${x.replace(/[^a-z0-9]+/g, " ").trim()} `;
  const wq = words(q);
  // knowledge intent ("find / show / list … notes / reports / documents") → demo knowledge search (rule-based)
  if (/(\bbul\b|\bara\b|goster|listele|\bfind\b|\bshow\b|\blist\b|\bsearch\b)/.test(q) && /(not|rapor|belge|dokuman|note|report|document|proje|project)/.test(q))
    return { id: "nl.know", group: "cmd.group.nl", icon: "knowledge", label: `${t("nav.knowledge")}: “${text.trim()}”`, sub: t("kn.ruleNote"), run: () => router.go(`#/knowledge/search/${encodeURIComponent(text.trim())}`) };
  if (/(islem|process)/.test(q)) return all.find((c) => c.id === "i.procs")!;
  if (/(docker|kapsayici|container)/.test(q)) return all.find((c) => c.id === "i.docker")!;
  if (/(atlas|ekosistem|ecosystem)/.test(q)) return all.find((c) => c.id === "nav.atlas")!;
  if (/(prompt)/.test(q)) return all.find((c) => c.id === "i.prompts")!;
  if (/(\bai\b|yapay zeka|ofis|office|claude|codex|gemini)/.test(q)) return all.find((c) => c.id === "i.office")!;
  if (/(depolama|storage|\bdisk\b|treemap)/.test(q)) return all.find((c) => c.id === "i.map")!;
  if (/(donanim|hardware|\bsistem\b|\bsystem\b|gpu|cpu|ram)/.test(q)) return all.find((c) => c.id === "i.explode")!;
  const proj = projects.find((p) => wq.includes(words(norm(p.name))) || wq.includes(words(p.id)));
  if (proj) return all.find((c) => c.id === `p.${proj.id}`)!;
  if (/(odak|focus|konsantr)/.test(q)) return all.find((c) => c.id === "a.focus")!;
  if (/(temizle|clean|onbellek|cache)/.test(q)) return all.find((c) => c.id === "a.cleanup")!;
  if (/(acik tema|light|aydinlik|tema(yi)? ac)/.test(q)) return { id: "nl.light", group: "cmd.group.nl", icon: "settings", label: t("set.theme") + ": " + t("set.light"), run: () => store.set({ theme: "light" }) };
  if (/(koyu|dark|karanlik)/.test(q)) return { id: "nl.dark", group: "cmd.group.nl", icon: "settings", label: t("set.theme") + ": " + t("set.dark"), run: () => store.set({ theme: "dark" }) };
  if (/(english|ingilizce)/.test(q)) return { id: "nl.en", group: "cmd.group.nl", icon: "settings", label: "Language: English", run: () => store.set({ lang: "en" }) };
  if (/(turkce|turkish)/.test(q)) return { id: "nl.tr", group: "cmd.group.nl", icon: "settings", label: "Dil: Türkçe", run: () => store.set({ lang: "tr" }) };
  if (/(oyun|game)/.test(q)) return all.find((c) => c.id === "ws.gamedev")!;
  if (/(ders|study|calis(ma)? plan|sinav)/.test(q)) return all.find((c) => c.id === "ws.study")!;
  if (/(gelistir|develop|kod|code)/.test(q)) return all.find((c) => c.id === "ws.development")!;
  if (/(calisma alan|workspace|oda|room)/.test(q)) return all.find((c) => c.id === "nav.workspaces")!;
  if (/(proje|project)/.test(q)) return all.find((c) => c.id === "nav.projects")!;
  if (/(ana (ekran|alan|sayfa)|home|giris)/.test(q)) return all.find((c) => c.id === "nav.home")!;
  return null;
}

// ── UI ───────────────────────────────────────────────────────────────────
let scrim: HTMLElement | null = null; let opener: HTMLElement | null = null;
let mode: "search" | "nl" = "search"; let visible: Cmd[] = []; let active = 0; let riskFor: Cmd | null = null;

export const commandOpen = () => !!scrim;
export function openCommand(from?: HTMLElement | null) {
  if (scrim) return;
  opener = from ?? (document.activeElement as HTMLElement); mode = "search"; riskFor = null;
  scrim = document.createElement("div"); scrim.className = "cmd-scrim";
  scrim.innerHTML = `<div class="cmd" role="dialog" aria-modal="true" aria-label="S Command">
    <div class="cmd__top"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg>
      <input id="cmd-input" type="text" role="combobox" aria-expanded="true" aria-controls="cmd-list" aria-autocomplete="list" autocomplete="off" spellcheck="false">
      <div class="seg cmd__mode" role="radiogroup" aria-label="Mode"><button type="button" role="radio" data-m="search"></button><button type="button" role="radio" data-m="nl"></button></div></div>
    <p class="cmd__note" id="cmd-note" hidden></p>
    <ul class="cmd__list" id="cmd-list" role="listbox"></ul>
    <div class="cmd__foot"></div></div>`;
  document.body.append(scrim);
  const input = $<HTMLInputElement>("#cmd-input", scrim)!;
  input.addEventListener("input", () => { riskFor = null; render(); });
  scrim.addEventListener("mousedown", (e) => { if (e.target === scrim) closeCommand(); });
  $(".cmd__mode", scrim)!.addEventListener("click", (e) => { const b = (e.target as Element).closest("button"); if (b) { mode = b.dataset.m as typeof mode; riskFor = null; render(); input.focus(); } });
  scrim.addEventListener("keydown", onKey);
  render(); input.focus();
  animate($(".cmd", scrim)!, [{ opacity: 0, transform: "translateY(-8px) scale(.985)" }, { opacity: 1, transform: "none" }], "smooth");
}
export function closeCommand() { scrim?.remove(); scrim = null; opener?.focus?.(); }

function onKey(e: KeyboardEvent) {
  if (!scrim) return;
  if (riskFor) {
    if (e.key === "Escape") { e.preventDefault(); riskFor = null; render(); $<HTMLInputElement>("#cmd-input", scrim)!.focus(); }
    return; // buttons in the risk panel handle themselves
  }
  if (e.key === "Escape") { e.preventDefault(); closeCommand(); }
  else if (e.key === "ArrowDown") { e.preventDefault(); if (visible.length) select((active + 1) % visible.length); }
  else if (e.key === "ArrowUp") { e.preventDefault(); if (visible.length) select((active - 1 + visible.length) % visible.length); }
  else if (e.key === "Enter") { e.preventDefault(); run(visible[active]); }
  else if (e.key === "Tab") { e.preventDefault(); mode = mode === "search" ? "nl" : "search"; render(); $<HTMLInputElement>("#cmd-input", scrim)!.focus(); }
}

function select(i: number) {
  active = i;
  $$(".cmd__opt", scrim!).forEach((o) => o.setAttribute("aria-selected", String(o.id === `cmd-opt-${i}`)));
  $("#cmd-input", scrim!)!.setAttribute("aria-activedescendant", `cmd-opt-${i}`);
  $(`#cmd-opt-${i}`, scrim!)?.scrollIntoView({ block: "nearest" });
}

function run(c?: Cmd) {
  if (!c) return;
  if (c.risky) { riskFor = c; render(); ($(".risk .btn", scrim!) as HTMLElement | null)?.focus(); return; }
  const rec = [c.id, ...store.get().recentCommands.filter((x) => x !== c.id)].slice(0, 5);
  store.set({ recentCommands: rec });
  if (c.proto || !c.run) { closeCommand(); toast(t("cmd.protoToast", { label: c.label })); return; }
  closeCommand(); c.run();
}

function render() {
  if (!scrim) return;
  const input = $<HTMLInputElement>("#cmd-input", scrim)!; const q = input.value; const list = $("#cmd-list", scrim)!;
  input.placeholder = t(mode === "nl" ? "cmd.nlPlaceholder" : "cmd.placeholder");
  $$("[data-m]", scrim).forEach((b) => { b.setAttribute("aria-checked", String(b.dataset.m === mode)); b.textContent = b.dataset.m === "nl" ? t("cmd.nl") : "⌕"; b.setAttribute("aria-label", b.dataset.m === "nl" ? t("cmd.nl") : "Search"); });
  const note = $("#cmd-note", scrim)!; note.hidden = mode !== "nl"; note.textContent = t("cmd.nlNote");
  $(".cmd__foot", scrim)!.innerHTML = `<span><kbd>↑</kbd><kbd>↓</kbd> ${esc(t("cmd.hint.nav"))}</span><span><kbd>Enter</kbd> ${esc(t("cmd.hint.run"))}</span><span><kbd>Tab</kbd> ${esc(t("cmd.hint.mode"))}</span><span><kbd>Esc</kbd> ${esc(t("cmd.hint.close"))}</span>`;

  if (riskFor) {
    list.innerHTML = `<li class="risk" role="presentation"><h3><svg class="i" aria-hidden="true"><use href="#i-warning"/></svg>${esc(t("cmd.risk.title"))}</h3>
      <p><b>${esc(riskFor.label)}</b><br>${esc(t("cmd.risk.body", { n: 4, size: (21.4).toLocaleString(locale(), { minimumFractionDigits: 1 }) + " GB" }))}</p>
      <ul><li>Cloud Comber/Library · 14,1 GB</li><li>S/spikes/tauri-smoke/src-tauri/target · 4,8 GB</li><li>AFET360/build · 1,9 GB</li><li>%LOCALAPPDATA%/pnpm-cache · 0,6 GB</li></ul>
      <p class="muted">${esc(t("cmd.risk.note"))} · ${esc(t("app.demoData"))}</p>
      <div class="acts"><button type="button" class="btn" data-risk="cancel">${esc(t("cmd.risk.cancel"))}</button><button type="button" class="btn btn--primary" data-risk="ok">${esc(t("cmd.risk.confirm"))}</button></div></li>`;
    list.querySelector('[data-risk="cancel"]')!.addEventListener("click", () => { riskFor = null; render(); input.focus(); });
    list.querySelector('[data-risk="ok"]')!.addEventListener("click", () => { closeCommand(); toast(t("cmd.protoToast", { label: riskFor?.label ?? "" })); });
    return;
  }

  let items: Cmd[] = [];
  if (mode === "nl") {
    const c = q.trim() ? understand(q) : null;
    items = c ? [{ ...c, group: "cmd.group.nl" }] : [];
    if (q.trim() && !c) { list.innerHTML = `<li class="cmd__empty" role="presentation">${esc(t("cmd.nl.unknown"))}</li>`; visible = []; input.removeAttribute("aria-activedescendant"); return; }
  } else {
    const all = commands();
    if (!q.trim()) {
      const rec = store.get().recentCommands.map((id) => all.find((c) => c.id === id)).filter(Boolean) as Cmd[];
      items = [...rec.map((c) => ({ ...c, group: "cmd.group.recent" })), ...all.filter((c) => !rec.includes(c))];
    } else {
      const nq = norm(q);
      items = all.map((c) => ({ c, score: score(nq, norm(`${c.label} ${c.sub ?? ""} ${c.keywords ?? ""}`), norm(c.label)) })).filter((x) => x.score > 0).sort((a, b) => b.score - a.score).map((x) => x.c);
    }
  }
  visible = items;
  if (!items.length) {
    list.innerHTML = q.trim() ? `<li class="cmd__empty" role="presentation">${esc(t("cmd.empty", { q }))}<small>${esc(t("cmd.emptyHint"))}</small></li>` : "";
    input.removeAttribute("aria-activedescendant"); return;
  }
  let group = ""; let html = "";
  items.forEach((c, i) => {
    if (c.group !== group) { group = c.group; html += `<li class="cmd__group" role="presentation">${esc(t(group))}</li>`; }
    const hint = c.proto ? `<span class="tag">${esc(t("cmd.proto"))}</span>` : c.hint && /^[A-Z]/.test(c.hint) && c.hint.length < 14 ? c.hint.split(" ").map((k) => `<kbd>${esc(k)}</kbd>`).join("") : c.hint ? `<span class="tag">${esc(c.hint)}</span>` : "";
    html += `<li class="cmd__opt" role="option" id="cmd-opt-${i}" aria-selected="false" data-i="${i}"><svg class="i" aria-hidden="true"><use href="#i-${c.icon}"/></svg><span class="t">${esc(c.label)}${c.sub ? `<small>${esc(c.sub)}</small>` : ""}</span><span class="h">${hint}</span></li>`;
  });
  list.innerHTML = html;
  $$(".cmd__opt", list).forEach((o) => { o.addEventListener("mousemove", () => select(+o.dataset.i!)); o.addEventListener("click", () => run(visible[+o.dataset.i!])); });
  select(0);
}
function score(q: string, hay: string, label: string) {
  if (label.startsWith(q)) return 100;
  if (hay.includes(q)) return 60;
  let i = 0; for (const ch of hay) if (ch === q[i]) i++;
  return i === q.length ? 20 : 0; // subsequence fuzzy match
}
