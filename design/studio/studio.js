// S — Brand Review Studio behaviour. Design-review tool only; no system data is read.
const root = document.documentElement;
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const h = (tag, attrs = {}, html = "") => { const e = document.createElement(tag); for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v); if (html) e.innerHTML = html; return e; };
const studio = (window.__studio = { ready: false, errors: [] });
window.addEventListener("error", (e) => studio.errors.push(String(e.message)));

const CONCEPTS = {
  a: {
    name: "Geometric Precision",
    why: "Mühendislik kesinliği. Tek çizgi, 4 birim kalınlık, yalnızca 90° ve 45° açılar. Pahlı köşeler S'nin eğrilerini temsil eder; 180° dönme simetrisi dengeyi kurar.",
    small: "16 px'de en güçlü okunurluk. Çizgiler piksel ızgarasına yakın oturur; pahlar 16 px'de hafifçe yumuşar.",
    risk: "Kare S formu genel bir aileye yakın. '5' ile karışma riskini sol üst pah azaltır.",
  },
  b: {
    name: "Spatial Continuity",
    why: "Mekânsal süreklilik. Üst şerit omurgada alt şeridin önünden geçer, alt kase arkasından çıkar. İki düzlem, tek hareket: Spatial Command Center fikrinin doğrudan ifadesi.",
    small: "16 px'de S okunur ama katman boşluğu (~0,8 px) kaybolur. Katman etkisi 24 px ve üzerinde görünür.",
    risk: "Boşluk bir maskeye dayanır. Kazıma ve tek renk baskı için dış hat versiyonu gerekir.",
  },
  c: {
    name: "Signal Identity",
    why: "Sinyal kimliği. Eliptik S'nin üst ucu ayrık bir noktaya dönüşür. Bu nokta, üründeki canlı etkinlik göstergesiyle aynı dili konuşur ve tek başına da kullanılabilir (Island, tepside durum).",
    small: "16 px'de S okunur; nokta 2–3 piksele iner. Tepside nokta durum rengi taşıyabilir.",
    risk: "Oranı daha dar. Çok küçük boyutta nokta gövdeye yaklaşır.",
  },
};
const VARIANTS = [["on-dark", "Koyu", "dark"], ["on-light", "Açık", "light"], ["mono", "Mono", "mono"], ["signal", "Signal", "signal"], ["appicon", "Uygulama", "app"]];
const SIZES = [16, 24, 32, 48, 64, 256];

const prefs = (() => { try { return JSON.parse(localStorage.getItem("s-studio-prefs") || "{}"); } catch { return {}; } })();
const savePrefs = () => { try { localStorage.setItem("s-studio-prefs", JSON.stringify(prefs)); } catch {} };
const motionScale = () => parseFloat(getComputedStyle(root).getPropertyValue("--s-motion-scale")) || 0;
const cssVar = (name, el = root) => getComputedStyle(el).getPropertyValue(name).trim();
const ms = (name) => parseFloat(cssVar(name)) || 0;

function toast(text) {
  const t = $("#toast"); t.textContent = text; t.hidden = false;
  clearTimeout(toast.timer); toast.timer = setTimeout(() => (t.hidden = true), 2200);
}

// Animate with tokens; under reduced motion swap to a 100 ms opacity fade.
function animate(el, frames, { dur = "--s-spring-smooth-dur", ease = "--s-spring-smooth" } = {}) {
  if (motionScale() === 0) {
    return el.animate([{ opacity: 0.4 }, { opacity: 1 }], { duration: 100, easing: "linear" });
  }
  return el.animate(frames, { duration: ms(dur), easing: cssVar(ease), fill: "both" });
}

// ── segmented controls (radiogroups) ─────────────────────────────────────
function bindSeg(seg, current, onPick) {
  const btns = $$("button", seg);
  const sync = (v) => btns.forEach((b) => { const on = b.dataset.value === v; b.setAttribute("aria-checked", on); b.tabIndex = on ? 0 : -1; });
  sync(current);
  if (!btns.some((b) => b.tabIndex === 0)) btns[0].tabIndex = 0;
  btns.forEach((b) => b.addEventListener("click", () => { sync(b.dataset.value); onPick(b.dataset.value); }));
  seg.addEventListener("keydown", (e) => {
    if (!["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"].includes(e.key)) return;
    e.preventDefault();
    const i = btns.indexOf(document.activeElement);
    const n = btns[(i + (e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : btns.length - 1)) % btns.length];
    n.focus(); n.click();
  });
}

function initPrefs() {
  const map = {
    theme: (v) => { if (v === "system") delete root.dataset.theme; else root.dataset.theme = v; },
    motion: (v) => { if (v === "system") delete root.dataset.motion; else root.dataset.motion = v; },
    density: (v) => { root.dataset.density = v; },
  };
  for (const seg of $$(".studio-bar [data-pref]")) {
    const key = seg.dataset.pref;
    const cur = key === "density" ? (root.dataset.density || "comfortable") : (root.dataset[key] || "system");
    bindSeg(seg, cur, (v) => { map[key](v); prefs[key] = v; savePrefs(); if (key === "theme") renderContrastNote(); });
  }
}

// ── icons ────────────────────────────────────────────────────────────────
async function loadIcons() {
  const [sprite, index] = await Promise.all([fetch("../brand/icons/sprite.svg").then((r) => r.text()), fetch("../brand/icons/index.json").then((r) => r.json())]);
  $("#icon-sprite").innerHTML = sprite;
  const groups = { nav: "navigasyon", action: "eylem", status: "durum", object: "nesne" };
  const grid = $("#icon-grid");
  for (const ic of index) {
    grid.append(h("div", { class: "icon-cell", "data-group": ic.group }, `<svg class="i" aria-hidden="true"><use href="#i-${ic.name}"/></svg><p>${ic.label}<small>${ic.name} · ${groups[ic.group]}</small></p>`));
  }
  return index;
}

// ── logos ────────────────────────────────────────────────────────────────
async function inlineCoverMarks() {
  for (const img of $$("[data-inline-logo]")) {
    const id = img.dataset.inlineLogo;
    let text = await fetch(`../brand/logos/s-${id}.svg`).then((r) => r.text());
    text = text.replace(/<!--[\s\S]*?-->/, "").replace(/s-b-gap-[\w-]+/g, `s-b-gap-cover-${id}`);
    const wrap = h("div", {}, text);
    const svg = wrap.querySelector("svg");
    svg.setAttribute("class", "cover__mark"); svg.setAttribute("aria-hidden", "true"); svg.removeAttribute("role");
    img.replaceWith(svg);
  }
}

function rasterize(src, size, canvas, { invert = false } = {}) {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      const ctx = canvas.getContext("2d");
      canvas.width = size; canvas.height = size;
      ctx.clearRect(0, 0, size, size);
      if (invert) ctx.filter = "invert(1)";
      ctx.drawImage(img, 0, 0, size, size);
      resolve();
    };
    img.onerror = () => { studio.errors.push(`raster failed: ${src}`); resolve(); };
    img.src = src;
  });
}

function renderConcepts() {
  const box = $("#concepts");
  for (const [id, c] of Object.entries(CONCEPTS)) {
    const card = h("article", { class: "concept", "aria-labelledby": `concept-${id}` });
    card.innerHTML = `
      <div class="concept__stage" data-bg="dark"><img src="../brand/logos/s-${id}-on-dark.svg" alt="Konsept ${id.toUpperCase()} — Void zemin üzerinde"></div>
      <div class="concept__body">
        <h3 class="concept__name" id="concept-${id}"><span>${id.toUpperCase()}</span>${c.name}</h3>
        <div class="seg" role="radiogroup" aria-label="Konsept ${id.toUpperCase()} görünümü">
          ${VARIANTS.map(([v, label]) => `<button type="button" role="radio" data-value="${v}">${label}</button>`).join("")}
        </div>
        <p class="concept__why">${c.why}</p>
        <ul class="concept__meta">
          <li><b>Küçük boyut:</b> ${c.small}</li>
          <li><b>Dikkat:</b> ${c.risk}</li>
        </ul>
      </div>`;
    box.append(card);
    const stage = $(".concept__stage", card); const img = $("img", stage);
    bindSeg($(".seg", card), "on-dark", (v) => {
      const [, label, bg] = VARIANTS.find(([x]) => x === v);
      stage.dataset.bg = bg;
      img.src = `../brand/logos/s-${id}-${v}.svg`;
      img.alt = `Konsept ${id.toUpperCase()} — ${label}`;
      animate(img, [{ opacity: 0, transform: "scale(0.96)" }, { opacity: 1, transform: "scale(1)" }]);
    });
  }
}

async function renderLadder() {
  const box = $("#ladder");
  const header = h("div", { class: "ladder-row", "data-bg": "dark", "aria-hidden": "true" });
  header.innerHTML = `<div class="ladder-row__name">Boyut</div>` + SIZES.map((s) => `<div class="ladder-cell">${s} px</div>`).join("") + `<div class="ladder-cell">16 px ×6</div>`;
  box.append(header);
  const jobs = [];
  for (const id of Object.keys(CONCEPTS)) {
    for (const [v, bg, label] of [["on-dark", "dark", "Koyu"], ["on-light", "light", "Açık"]]) {
      const row = h("div", { class: "ladder-row", "data-bg": bg, role: "group", "aria-label": `Konsept ${id.toUpperCase()} ${label}` });
      row.innerHTML = `<div class="ladder-row__name"><b>${id.toUpperCase()} · ${CONCEPTS[id].name}</b>${label} zemin</div>` +
        SIZES.map((s) => `<div class="ladder-cell"><img src="../brand/logos/s-${id}-${v}.svg" width="${s}" height="${s}" alt="${s} piksel"></div>`).join("") +
        `<div class="ladder-cell"><canvas aria-label="16 piksel rasterleştirme, 6 kat büyütülmüş" role="img"></canvas></div>`;
      box.append(row);
      jobs.push(rasterize(`../brand/logos/s-${id}-${v}.svg`, 16, $("canvas", row)));
    }
  }
  await Promise.all(jobs);
}

async function renderDesk() {
  const zoom = $("#desk-zoom");
  const draw = async (id) => {
    $$("[data-desk-icon]").forEach((img) => (img.src = `../brand/logos/s-${id}-appicon.svg`, img.alt = `S uygulama simgesi, konsept ${id.toUpperCase()}`));
    $$("[data-desk-tray]").forEach((img) => {
      img.src = `../brand/logos/s-${id}-mono.svg`;
      img.style.filter = img.closest("[data-theme]").dataset.theme === "dark" ? "invert(1)" : "none";
    });
    zoom.innerHTML = "";
    const items = [
      [`s-${id}-appicon.svg`, 24, "Görev çubuğu · 24 px (%100)", false, "#1c1c1f"],
      [`s-${id}-appicon.svg`, 36, "Görev çubuğu · 36 px (%150)", false, "#1c1c1f"],
      [`s-${id}-mono.svg`, 16, "Tepsi · 16 px (%100, koyu)", true, "#1c1c1f"],
      [`s-${id}-mono.svg`, 24, "Tepsi · 24 px (%150, açık)", false, "#f3f3f5"],
    ];
    await Promise.all(items.map(async ([file, size, label, invert, bg]) => {
      const cell = h("div", { class: "zoom" });
      const cv = h("canvas", { role: "img", "aria-label": `${label}, piksel büyütme` });
      cv.style.background = bg;
      cell.append(cv, document.createTextNode(label));
      zoom.append(cell);
      await rasterize(`../brand/logos/${file}`, size, cv, { invert });
    }));
  };
  bindSeg($("#desk-concept"), "a", draw);
  await draw("a");
}

// ── color ────────────────────────────────────────────────────────────────
const hexToRgb = (c) => { const m = c.match(/^#([0-9a-f]{6})$/i); if (m) { const n = parseInt(m[1], 16); return { r: n >> 16, g: (n >> 8) & 255, b: n & 255, a: 1 }; } const r = c.match(/rgba?\(([^)]+)\)/); const p = r[1].split(",").map((x) => parseFloat(x)); return { r: p[0], g: p[1], b: p[2], a: p[3] ?? 1 }; };
const over = (f, b) => ({ r: f.r * f.a + b.r * (1 - f.a), g: f.g * f.a + b.g * (1 - f.a), b: f.b * f.a + b.b * (1 - f.a), a: 1 });
const lin = (v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
const lum = (c) => 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
const toHex = (c) => "#" + [c.r, c.g, c.b].map((v) => Math.round(v).toString(16).padStart(2, "0")).join("").toUpperCase();

function renderColor(tokens) {
  const P = tokens.primitive.color;
  const base = [["Void", "void"], ["Carbon", "carbon"], ["Graphite", "graphite"], ["Titanium", "titanium"], ["Pearl", "pearl"], ["Signal Orange", "signal-500"]];
  const sw = $("#swatches");
  for (const [name, key] of base) {
    sw.append(h("div", { class: "sw" }, `<div class="sw__chip" style="background:${P[key]}"></div><div class="sw__meta"><p class="sw__name">${name}</p><p class="sw__hex">${P[key]}</p></div>`));
  }
  const ramp = h("div", { class: "ramp", role: "img", "aria-label": "Nötr ve Signal rampası" });
  ["void", "neutral-925", "carbon", "neutral-850", "neutral-800", "graphite", "neutral-700", "neutral-600", "neutral-500", "neutral-450", "titanium", "neutral-350", "neutral-250", "neutral-200", "neutral-150", "pearl", "white", "signal-300", "signal-400", "signal-500", "signal-600", "signal-700"]
    .forEach((k) => { const s = h("span", { title: `${k} ${P[k]}` }); s.style.background = P[k]; ramp.append(s); });
  sw.append(ramp);

  const ROLE_NAMES = {
    "bg-primary": "Primary background", "bg-secondary": "Secondary background", "surface-elevated": "Elevated surface", "surface-raised": "Raised control",
    "surface-translucent": "Translucent surface", "text-primary": "Primary text", "text-secondary": "Secondary text", "text-muted": "Muted text",
    "border-default": "Border", "focus-ring": "Focus", "selection-bg": "Selection", "accent": "Accent", "success": "Success", "warning": "Warning", "error": "Error", "info": "Information",
  };
  for (const theme of ["dark", "light"]) {
    const box = $(`#roles-${theme}`);
    box.innerHTML = `<p class="roles__title">${theme === "dark" ? "Koyu tema" : "Açık tema"}</p><div class="roles__list"></div>`;
    const list = $(".roles__list", box);
    for (const [key, label] of Object.entries(ROLE_NAMES)) {
      const val = cssVar(`--s-${key}`, box);
      list.append(h("div", { class: "role" }, `<span class="role__chip" style="background:var(--s-${key})"></span><span class="role__txt"><p class="role__name">${label}</p><p class="role__val">--s-${key} · ${val.replace(/\s+/g, "")}</p></span>`));
    }
  }

  // live contrast from tokens (same math as build.mjs)
  const resolve = (v) => { const m = typeof v === "string" && v.match(/^\{primitive\.color\.(.+)\}$/); return m ? P[m[1]] : v; };
  const box = $("#contrast");
  let fails = 0;
  for (const theme of ["dark", "light"]) {
    const T = tokens.semantic.color[theme];
    const bgBase = hexToRgb(resolve(T["bg-primary"]));
    const col = (n) => { const c = hexToRgb(resolve(T[n])); return c.a < 1 ? over(c, bgBase) : c; };
    const rows = tokens.contrastChecks.map((c) => {
      const bg = col(c.bg); const f0 = hexToRgb(resolve(T[c.fg])); const fg = f0.a < 1 ? over(f0, bg) : f0;
      const r = ratio(fg, bg); const ok = r >= c.min; if (!ok) fails++;
      return `<tr><td><span class="cpair" style="background:${toHex(bg)};color:${toHex(fg)}">Aa</span></td><td>${c.usage}<br><span class="mono muted">${c.fg} / ${c.bg}</span></td><td class="num">${r.toFixed(2)}:1</td><td class="num">≥ ${c.min}</td><td class="${ok ? "pass" : "fail"}">${ok ? "PASS" : "FAIL"}</td></tr>`;
    }).join("");
    box.append(h("div", { class: "ctable" }, `<h4>${theme === "dark" ? "Koyu tema" : "Açık tema"}</h4><table><tbody>${rows}</tbody></table>`));
  }
  studio.contrastFailures = fails;
}
function renderContrastNote() { /* contrast is computed from tokens, independent of the page theme */ }

// ── type ─────────────────────────────────────────────────────────────────
function renderType(tokens) {
  const src = "istanbul ıslak ılık izmir";
  $("#tr-case").innerHTML = `<span class="mono muted">"${src}"</span><br>tr-TR → <strong>${src.toLocaleUpperCase("tr-TR")}</strong><br><span class="muted">varsayılan → ${src.toUpperCase()}</span>`;
  const samples = {
    hero: "S", display: "Komuta merkezi", headline: "Çalışma alanın hazır", "title-lg": "Projeler · 12 aktif", title: "Depolama özeti",
    "body-lg": "Gerçek veri, açık izin, sakin bir arayüz.", body: "İzin verilen klasörlerde proje keşfi ve teknoloji tespiti.", label: "Son değişiklik · 4 dk önce",
    caption: "Kaynak: PDH · 1 sn önce", overline: "Sistem uyarıları", "metric-xl": "1.284,56", metric: "%37,4 · 3,82 GHz", data: "127.0.0.1:5173 · PID 18244", code: "graphify update .", kbd: "Ctrl K",
  };
  const box = $("#type-scale");
  for (const [role, r] of Object.entries(tokens.typography.role)) {
    const fam = { ui: "Inter", display: "Space Grotesk", mono: "JetBrains Mono" }[r.family];
    const size = role === "hero" ? 72 : r.size;
    const style = `font-family:var(--s-font-${r.family});font-size:${size}px;line-height:${r.line};font-weight:${r.weight};letter-spacing:${r.tracking};${r.transform ? "text-transform:uppercase;" : ""}${r.numeric ? `font-variant-numeric:${r.numeric};` : ""}`;
    box.append(h("div", { class: "ts-row" }, `<span class="ts-name">${role}</span><span class="ts-meta">${fam} · ${r.size}/${r.line} · ${r.weight}${role === "hero" ? " (72 px önizleme)" : ""}</span><span class="ts-sample" style="${style}">${samples[role] || "Örnek"}</span>`));
  }
}

// ── dock ─────────────────────────────────────────────────────────────────
function renderDock() {
  const items = [["home", "Ana alan"], ["projects", "Projeler"], ["workspaces", "Çalışma alanları"], ["ai", "AI Center"], ["system", "Sistem"], ["storage", "Depolama"], ["knowledge", "Bilgi"], ["automations", "Otomasyonlar"], ["timeline", "Zaman şeridi"], "|", ["command", "S Command"], ["settings", "Ayarlar"]];
  const dock = $("#sdock");
  const btns = [];
  for (const it of items) {
    if (it === "|") { dock.append(h("span", { class: "sdock__sep", "aria-hidden": "true" })); continue; }
    const [icon, label] = it;
    const b = h("button", { type: "button", class: "sdock__item", "aria-label": label, tabindex: btns.length ? "-1" : "0" }, `<svg class="i" aria-hidden="true"><use href="#i-${icon}"/></svg><span class="sdock__tip" aria-hidden="true">${label}</span>`);
    if (!btns.length) b.setAttribute("aria-current", "page");
    b.addEventListener("click", () => {
      if (icon === "command") { openPalette(b); return; }
      btns.forEach((x) => x.removeAttribute("aria-current")); b.setAttribute("aria-current", "page");
      $("#dock-status").textContent = `Aktif oda: ${label}`;
    });
    dock.append(b); btns.push(b);
  }
  dock.addEventListener("keydown", (e) => {
    const i = btns.indexOf(document.activeElement); if (i < 0) return;
    let n = null;
    if (e.key === "ArrowRight") n = btns[(i + 1) % btns.length];
    if (e.key === "ArrowLeft") n = btns[(i - 1 + btns.length) % btns.length];
    if (e.key === "Home") n = btns[0];
    if (e.key === "End") n = btns[btns.length - 1];
    if (n) { e.preventDefault(); btns[i].tabIndex = -1; n.tabIndex = 0; n.focus(); }
  });
}

// ── command palette ──────────────────────────────────────────────────────
const COMMANDS = [
  ["Eylemler", "focus", "Odak oturumu başlat", "Ctrl Shift F"], ["Eylemler", "workspaces", "Development workspace'ini aç", ""],
  ["Eylemler", "storage", "Depolama taraması başlat…", "onay ister"], ["Eylemler", "island", "S Island'ı göster", ""],
  ["Projeler", "repo", "S — C:\\Proje\\S", "örnek"], ["Projeler", "repo", "Örnek proje · Unity", "örnek"],
  ["Workspace'ler", "workspaces", "Game Development", ""], ["Workspace'ler", "workspaces", "Study", ""],
  ["Ayarlar", "settings", "Tema: açık / koyu", ""], ["Ayarlar", "settings", "Kısayollar: Alt + Space", ""],
];
let paletteOpener = null; let active = 0; let visible = [];
function renderPaletteList(q) {
  const list = $("#cpal-list"); list.innerHTML = "";
  const norm = (s) => s.toLocaleLowerCase("tr-TR");
  visible = COMMANDS.filter((c) => norm(c[2]).includes(norm(q)) || norm(c[0]).includes(norm(q)));
  if (!visible.length) { list.append(h("li", { class: "cpal__empty", role: "presentation" }, `"${q.replace(/</g, "&lt;")}" için sonuç yok`)); $("#cpal-input").removeAttribute("aria-activedescendant"); return; }
  let group = "";
  visible.forEach((c, i) => {
    if (c[0] !== group) { group = c[0]; list.append(h("li", { class: "cpal__group", role: "presentation" }, group)); }
    const li = h("li", { class: "cpal__opt", role: "option", id: `opt-${i}`, "aria-selected": "false" }, `<svg class="i" aria-hidden="true"><use href="#i-${c[1]}"/></svg><span class="t">${c[2]}</span><span class="h">${c[3]}</span>`);
    li.addEventListener("mousemove", () => select(i)); li.addEventListener("click", () => choose(i));
    list.append(li);
  });
  select(0);
}
function select(i) {
  active = i; $$(".cpal__opt").forEach((o) => o.setAttribute("aria-selected", o.id === `opt-${i}`));
  $("#cpal-input").setAttribute("aria-activedescendant", `opt-${i}`);
  $(`#opt-${i}`)?.scrollIntoView({ block: "nearest" });
}
function choose(i) { const c = visible[i]; if (!c) return; closePalette(); toast(`Önizleme: "${c[2]}" seçildi — eylem çalıştırılmadı`); }
function openPalette(opener = document.activeElement) {
  paletteOpener = opener; const scrim = $("#palette-scrim"); scrim.hidden = false;
  const input = $("#cpal-input"); input.value = ""; renderPaletteList(""); input.focus();
  animate($("#cpal"), [{ opacity: 0, transform: "translateY(-8px) scale(0.98)" }, { opacity: 1, transform: "none" }]);
  studio.paletteOpen = true;
}
function closePalette() { $("#palette-scrim").hidden = true; studio.paletteOpen = false; paletteOpener?.focus?.(); }
function initPalette() {
  $("#open-palette").addEventListener("click", (e) => openPalette(e.currentTarget));
  $("#cpal-input").addEventListener("input", (e) => renderPaletteList(e.target.value));
  $("#palette-scrim").addEventListener("mousedown", (e) => { if (e.target.id === "palette-scrim") closePalette(); });
  $("#cpal").addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); if (visible.length) select((active + 1) % visible.length); }
    else if (e.key === "ArrowUp") { e.preventDefault(); if (visible.length) select((active - 1 + visible.length) % visible.length); }
    else if (e.key === "Enter") { e.preventDefault(); choose(active); }
    else if (e.key === "Escape") { e.preventDefault(); closePalette(); }
    else if (e.key === "Tab") { e.preventDefault(); $("#cpal-input").focus(); } // focus trap: single focusable
  });
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); $("#palette-scrim").hidden ? openPalette() : closePalette(); }
    if (e.key === "Escape" && !$("#stage-l3").hidden) { $("#stage-l3").hidden = true; $("#toggle-l3").setAttribute("aria-pressed", "false"); $("#toggle-l3").focus(); }
  });
}

// ── island ───────────────────────────────────────────────────────────────
function initIsland() {
  const isl = $("#sisland"); const btn = $("#island-toggle"); const body = $("#island-body");
  btn.addEventListener("click", () => {
    const open = isl.dataset.open !== "true";
    const from = isl.getBoundingClientRect();
    isl.dataset.open = open; btn.setAttribute("aria-expanded", open); body.hidden = !open;
    const to = isl.getBoundingClientRect();
    animate(isl, [{ width: `${from.width}px`, height: `${from.height}px` }, { width: `${to.width}px`, height: `${to.height}px` }], { dur: "--s-spring-gentle-dur", ease: "--s-spring-gentle" })
      .finished.then((a) => a.cancel?.()).catch(() => {});
  });
  let left = 25 * 60; let timer = null;
  const fmt = () => `${String(Math.floor(left / 60)).padStart(2, "0")}:${String(left % 60).padStart(2, "0")}`;
  $("#island-start").addEventListener("click", (e) => {
    if (timer) { clearInterval(timer); timer = null; e.currentTarget.textContent = "Devam"; return; }
    e.currentTarget.textContent = "Duraklat";
    timer = setInterval(() => { if (document.hidden) return; left = Math.max(0, left - 1); $("#island-timer").textContent = fmt(); if (!left) { clearInterval(timer); timer = null; } }, 1000);
  });
}

// ── surfaces ─────────────────────────────────────────────────────────────
function initSurfaces() {
  const t = $("#toggle-l3"); const l3 = $("#stage-l3");
  t.addEventListener("click", () => {
    l3.hidden = !l3.hidden; t.setAttribute("aria-pressed", String(!l3.hidden));
    if (!l3.hidden) { animate(l3, [{ opacity: 0 }, { opacity: 1 }], { dur: "--s-dur-md", ease: "--s-ease-standard" }); $("[data-close-l3]", l3).focus(); }
  });
  $$("[data-close-l3]").forEach((b) => b.addEventListener("click", () => { l3.hidden = true; t.setAttribute("aria-pressed", "false"); t.focus(); }));
}

// ── motion ───────────────────────────────────────────────────────────────
function initMotion(tokens) {
  const grid = $("#motion-grid");
  const tracks = [
    ["--s-dur-xs", "--s-ease-standard", "dur-xs · standard", "mikro, hover"],
    ["--s-dur-sm", "--s-ease-standard", "dur-sm · standard", "basma, seçim"],
    ["--s-dur-md", "--s-ease-enter", "dur-md · enter", "panel girişi"],
    ["--s-dur-sm", "--s-ease-exit", "dur-sm · exit", "kapanış"],
    ["--s-dur-lg", "--s-ease-enter", "dur-lg · enter", "oda geçişi"],
    ["--s-dur-xl", "--s-ease-standard", "dur-xl · standard", "üst sınır"],
    ["--s-spring-snappy-dur", "--s-spring-snappy", "spring-snappy", "kontroller · Dock basma"],
    ["--s-spring-smooth-dur", "--s-spring-smooth", "spring-smooth", "Dock, palette, panel"],
    ["--s-spring-gentle-dur", "--s-spring-gentle", "spring-gentle", "Island, mekânsal kamera"],
  ];
  for (const [dur, ease, name, use] of tracks) {
    const el = h("div", { class: "mtrack" }, `<div class="mtrack__head"><span class="mtrack__name" lang="en">${name}</span><span class="mtrack__val">${Math.round(ms(dur))} ms · ${use}</span></div><div class="mtrack__rail"><span class="mtrack__ball ${name.startsWith("spring") ? "is-accent" : ""}"></span></div><button type="button" class="btn btn--sm">Oynat</button>`);
    grid.append(el);
    let atEnd = false;
    $("button", el).addEventListener("click", () => {
      const ball = $(".mtrack__ball", el); const dist = $(".mtrack__rail", el).clientWidth - 28;
      const [a, b] = atEnd ? [dist, 0] : [0, dist]; atEnd = !atEnd;
      if (motionScale() === 0) { ball.style.transform = `translateX(${b}px)`; ball.animate([{ opacity: 0.3 }, { opacity: 1 }], { duration: 100 }); return; }
      ball.animate([{ transform: `translateX(${a}px)` }, { transform: `translateX(${b}px)` }], { duration: ms(dur), easing: cssVar(ease), fill: "forwards" });
    });
  }
  // room transition
  let inB = false;
  $("#play-room").addEventListener("click", () => {
    const [from, to] = inB ? [$("#room-b"), $("#room-a")] : [$("#room-a"), $("#room-b")]; inB = !inB;
    to.hidden = false;
    animate(from, [{ opacity: 1, transform: "scale(1)" }, { opacity: 0, transform: "scale(0.97)" }], { dur: "--s-dur-sm", ease: "--s-ease-exit" }).finished.then(() => { from.hidden = true; });
    animate(to, [{ opacity: 0, transform: "scale(1.02)" }, { opacity: 1, transform: "scale(1)" }], { dur: "--s-dur-lg", ease: "--s-ease-enter" });
  });
  let big = false;
  $("#play-win").addEventListener("click", () => {
    const w = $("#winbox"); const from = [w.offsetWidth, w.offsetHeight]; big = !big;
    w.style.width = big ? "86%" : "44%"; w.style.height = big ? "80%" : "40%";
    animate(w, [{ width: `${from[0]}px`, height: `${from[1]}px` }, { width: `${w.offsetWidth}px`, height: `${w.offsetHeight}px` }], { dur: "--s-spring-smooth-dur", ease: "--s-spring-smooth" })
      .finished.then((a) => a.cancel?.()).catch(() => {});
  });
  $("#play-load").addEventListener("click", () => {
    const bar = $("#loadbar"); const txt = $("#load-text"); bar.hidden = false; txt.textContent = "Yükleniyor…";
    const anim = motionScale() === 0 ? null : bar.animate([{ backgroundPosition: "-40% 0, 0 0" }, { backgroundPosition: "140% 0, 0 0" }], { duration: 1100, iterations: Infinity, easing: "ease-in-out" });
    setTimeout(() => { anim?.cancel(); bar.hidden = true; txt.textContent = "Tamamlandı"; }, 2000);
  });
  let camOn = false;
  $("#play-cam").addEventListener("click", () => {
    const cam = $("#cam"); camOn = !camOn;
    const a = "rotateX(0deg) rotateY(0deg) translateZ(0)"; const b = "rotateX(22deg) rotateY(-28deg) translateZ(-20px)";
    animate(cam, [{ transform: camOn ? a : b }, { transform: camOn ? b : a }], { dur: "--s-spring-gentle-dur", ease: "--s-spring-gentle" });
  });
}

// ── logo preference note ─────────────────────────────────────────────────
function initPref() {
  bindSeg($("[data-logo-pref]"), prefs.logo ?? "", (v) => { prefs.logo = v; savePrefs(); toast(v ? `Not alındı: ${v.toUpperCase()} (yalnızca bu tarayıcıda)` : "Not temizlendi"); });
}

// ── boot ─────────────────────────────────────────────────────────────────
(async () => {
  try {
    initPrefs();
    const tokens = await fetch("../tokens/tokens.json").then((r) => r.json());
    await loadIcons();
    await inlineCoverMarks();
    renderConcepts();
    await renderLadder();
    await renderDesk();
    renderColor(tokens);
    renderType(tokens);
    renderDock();
    initPalette();
    initIsland();
    initSurfaces();
    initMotion(tokens);
    initPref();
    studio.ready = true;
  } catch (e) {
    studio.errors.push(String(e && e.stack || e));
    console.error(e);
  }
})();
