// Tiny DOM helpers — no framework.
export const $ = <T extends Element = HTMLElement>(sel: string, root: ParentNode = document) => root.querySelector(sel) as T | null;
export const $$ = <T extends Element = HTMLElement>(sel: string, root: ParentNode = document) => [...root.querySelectorAll(sel)] as T[];

const ESC: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
export const esc = (s: unknown) => String(s ?? "").replace(/[&<>"']/g, (c) => ESC[c]);

/** Tagged template: interpolated values are escaped unless wrapped with raw(). */
export class Raw { readonly value: string; constructor(value: string) { this.value = value; } }
export const raw = (s: string) => new Raw(s);
export function html(strings: TemplateStringsArray, ...vals: unknown[]): Raw {
  let out = strings[0];
  vals.forEach((v, i) => {
    const part = Array.isArray(v) ? v.map((x) => (x instanceof Raw ? x.value : esc(x))).join("") : v instanceof Raw ? v.value : v === false || v == null ? "" : esc(v);
    out += part + strings[i + 1];
  });
  return new Raw(out);
}

export function mount(el: Element, content: Raw | string) {
  el.innerHTML = content instanceof Raw ? content.value : content;
}

export function el<K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Record<string, string> = {}, content?: Raw | string) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  if (content !== undefined) mount(e, content);
  return e;
}

export const icon = (name: string, cls = "i") => raw(`<svg class="${cls}" aria-hidden="true" focusable="false"><use href="#i-${name}"/></svg>`);

/** Delegated event listener. */
export function on<K extends keyof HTMLElementEventMap>(root: Element | Document, type: K, sel: string, fn: (ev: HTMLElementEventMap[K], target: HTMLElement) => void) {
  const h = (ev: Event) => {
    const t = (ev.target as Element | null)?.closest?.(sel) as HTMLElement | null;
    if (t && (root === document || (root as Element).contains(t))) fn(ev as HTMLElementEventMap[K], t);
  };
  root.addEventListener(type, h);
  return () => root.removeEventListener(type, h);
}

/** Roving tabindex across items; arrow keys move focus. Returns cleanup. */
export function roving(container: HTMLElement, itemSel: string, opts: { orientation?: "horizontal" | "vertical" | "grid"; columns?: () => number } = {}) {
  const items = () => $$<HTMLElement>(itemSel, container).filter((x) => !x.hidden && x.offsetParent !== null);
  const ensure = () => {
    const list = items();
    if (!list.length) return;
    if (!list.some((x) => x.tabIndex === 0)) list.forEach((x, i) => (x.tabIndex = i === 0 ? 0 : -1));
  };
  const key = (e: KeyboardEvent) => {
    const list = items();
    const i = list.indexOf(document.activeElement as HTMLElement);
    if (i < 0) return;
    const o = opts.orientation ?? "horizontal";
    const cols = o === "grid" ? Math.max(1, opts.columns?.() ?? 1) : 1;
    let n = -1;
    if (e.key === "ArrowRight" && o !== "vertical") n = i + 1;
    else if (e.key === "ArrowLeft" && o !== "vertical") n = i - 1;
    else if (e.key === "ArrowDown") n = o === "grid" ? i + cols : o === "vertical" ? i + 1 : -1;
    else if (e.key === "ArrowUp") n = o === "grid" ? i - cols : o === "vertical" ? i - 1 : -1;
    else if (e.key === "Home") n = 0;
    else if (e.key === "End") n = list.length - 1;
    if (n < 0 && !["Home"].includes(e.key)) { if (e.key === "ArrowLeft" || e.key === "ArrowUp") return; }
    if (n >= 0 && n < list.length) {
      e.preventDefault();
      list.forEach((x) => (x.tabIndex = -1));
      list[n].tabIndex = 0; list[n].focus();
    }
  };
  container.addEventListener("keydown", key);
  container.addEventListener("focusin", (e) => {
    const t = e.target as HTMLElement;
    if (t.matches(itemSel)) { items().forEach((x) => (x.tabIndex = -1)); t.tabIndex = 0; }
  });
  ensure();
  return { refresh: ensure, destroy: () => container.removeEventListener("keydown", key) };
}
