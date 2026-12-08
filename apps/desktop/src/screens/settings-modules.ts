// Settings › Modules (Phase 21, ADR-0031): what S consists of and what is on. The switch is real: Rust refuses the
// module's commands and stops what it runs. Only modules that exist in this build are listed.
import "../core/i18n-bkp";
import "../styles/center.css";
import "../styles/backup.css";
import { commands, type ModuleInfo_Serialize as Info } from "../ipc/bindings";
import { t, hasKey } from "../core/i18n";
import { esc } from "../core/dom";
import { toast } from "../components/ui";

const name = (id: string) => (hasKey(`mod.n.${id}`) ? t(`mod.n.${id}`) : id);
const err = (e: unknown) => { const k = (e as { messageKey?: string } | null)?.messageKey; return t(typeof k === "string" && k.startsWith("errors.module.") && hasKey(k) ? k : "errors.module.state"); };

function card(m: Info) {
  const x = m.manifest; const n = name(x.id); const on = m.state !== "disabled";
  const dl = (k: string, v: string) => `<dt>${esc(t(k))}</dt><dd>${v}</dd>`;
  const deps = x.dependencies.map((d) => (d.optional ? t("mod.opt", { m: name(d.id) }) : name(d.id))).join(", ") || t("mod.depsNone");
  const note = x.policy === "core" ? t("mod.coreD") : x.policy === "locked" ? t("mod.lockedD") : m.neededBy.length ? t("mod.neededBy", { m: m.neededBy.map(name).join(", ") }) : "";
  return `<li class="mod-item" data-m="${esc(x.id)}"><div class="mod-item__h"><h3>${esc(n)}</h3><span class="tag">${esc(t(`mod.${x.policy}`))}</span><span class="uni-meta">${esc(t(`mod.s.${m.state}`))}${m.why ? ` · ${esc(t(`mod.w.${m.why}`))}` : ""}</span>
      ${x.policy === "optional" ? `<input class="switch" type="checkbox" ${on ? "checked" : ""} ${m.canToggle ? "" : "disabled"} aria-label="${esc(t("mod.toggle", { m: n }))}">` : ""}</div>${note ? `<p>${esc(note)}</p>` : ""}
    <details><summary>${esc(t("mod.details"))}</summary><dl class="uni-dl">${dl("mod.version", esc(x.version))}${dl("mod.support", esc(t("mod.windows")))}${dl("mod.deps", esc(deps))}
      ${dl("mod.provides", x.provides.map((c) => `<code>${esc(c)}</code>`).join(" ") || "—")}
      ${dl("mod.perms", x.permissions.length ? `<ul>${x.permissions.map((p) => `<li><code>${esc(p.capability)}</code> · ${esc(t(`mod.r.${p.risk}`))} · ${esc(t(`mod.sc.${p.scope}`))} · ${esc(t(`mod.co.${p.consent}`))}</li>`).join("")}</ul>` : "—")}
      ${x.resources.length ? dl("mod.resources", esc(x.resources.join(", "))) : ""}${dl("mod.budget", esc(t("mod.budgetV", { a: x.budget.activeMb, i: x.budget.idleMb, p: x.budget.processes })))}</dl></details></li>`;
}

export async function fillModules(el: HTMLElement) {
  const draw = (l: Info[]) => {
    const open = new Set([...el.querySelectorAll<HTMLElement>("details[open]")].map((d) => d.closest<HTMLElement>("[data-m]")?.dataset.m));
    const rank = { optional: 0, core: 1, locked: 2 };
    el.innerHTML = `<p class="se-note">${esc(t("mod.lede"))}</p><ul class="mod-list">${[...l].sort((a, b) => rank[a.manifest.policy] - rank[b.manifest.policy] || name(a.manifest.id).localeCompare(name(b.manifest.id))).map(card).join("")}</ul>`;
    for (const id of open) el.querySelector(`[data-m="${id}"] details`)?.setAttribute("open", "");
    el.removeAttribute("aria-busy");
  };
  try { draw(await commands.modulesList()); } catch (e) { el.removeAttribute("aria-busy"); el.textContent = err(e); return; }
  // property, not addEventListener: the panel can be filled again
  el.onchange = async (e) => {
    const sw = e.target as HTMLInputElement; const id = sw.closest<HTMLElement>("[data-m]")?.dataset.m; if (!id || !sw.classList.contains("switch")) return;
    try { draw(await commands.modulesSetEnabled(id, sw.checked)); } catch (x) { toast(err(x)); draw(await commands.modulesList()); }
    el.querySelector<HTMLElement>(`[data-m="${CSS.escape(id)}"] .switch`)?.focus();
  };
}
