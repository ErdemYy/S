// @ts-check
// S Browser interface logic. Runs only in the trusted interface view (own in-private profile, embedded files, strict
// CSP). Web pages never run here. Every text from pages (titles, addresses) is inserted with textContent — never as
// HTML (docs/SECURITY_MODEL.md §15). Decisions are taken by the host; this file shows state and sends typed requests.
'use strict';

/* global t, setLang, SB_LANG */
// @ts-ignore — provided by WebView2
const WV = window.chrome.webview;

/** @typedef {{id:number,url:string,title:string,life:string,pinned:boolean,group:number|null,space:number|null,muted:boolean,audible:boolean,capturing:boolean,downloading:number,keepAwake:boolean,loading:boolean,back:boolean,fwd:boolean,loaded:boolean,cert:number|null,internal:string|null,lowMemory:boolean}} Tab */

const S = {
  /** @type {any} */ settings: null,
  profile: 'default',
  private: false,
  /** @type {any[]} */ profiles: [],
  /** @type {any} */ st: { tabs: [], groups: [], panes: [], active: null, focusPane: 0, closed: 0, live: {} },
  /** @type {Map<number,string>} */ fav: new Map(),
  /** @type {any[]} */ downloads: [],
  /** @type {string[]} */ engines: [],
  /** @type {any[]} */ spaces: [],
  /** @type {any[]} */ bms: [],
  version: '', runtime: '', downloadDir: '', test: false, systemDark: false,
  sideCollapsed: false,
  overlays: 0,
  ready: false,
};

// ── basics ──

/** @param {any} m */
function post(m) { WV.postMessage(m); }

let reqId = 1;
/** @type {Map<number,{res:(v:any)=>void, rej:(e:any)=>void}>} */
const waits = new Map();
/** @param {any} q @returns {Promise<any>} */
function req(q) {
  return new Promise((res, rej) => {
    const id = reqId++;
    waits.set(id, { res, rej });
    post({ t: 'req', id, q });
  });
}

/**
 * @param {string} tag
 * @param {Record<string, any>|null} [p]
 * @param {...any} kids
 * @returns {HTMLElement}
 */
function h(tag, p, ...kids) {
  const e = document.createElement(tag);
  if (p) for (const k of Object.keys(p)) {
    const v = p[k];
    if (v === undefined || v === null || v === false) continue;
    if (k === 'class') e.className = v;
    else if (k === 'text') e.textContent = String(v);
    else if (k.startsWith('on') && typeof v === 'function') e.addEventListener(k.slice(2), v);
    else if (k === 'value') /** @type {any} */ (e).value = v;
    else if (k === 'checked') /** @type {any} */ (e).checked = !!v;
    else e.setAttribute(k, v === true ? '' : String(v));
  }
  for (const c of kids.flat(3)) {
    if (c === null || c === undefined || c === false) continue;
    e.append(c instanceof Node ? c : String(c));
  }
  return e;
}

const ICONS = {
  back: 'M15 18l-6-6 6-6', fwd: 'M9 18l6-6-6-6', reload: 'M20 12a8 8 0 1 1-2.34-5.66M20 4v5h-5',
  x: 'M6 6l12 12M18 6L6 18', home: 'M3 11l9-7 9 7M5 9.5V20h5v-6h4v6h5V9.5', lock: 'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3',
  warn: 'M12 3l9.5 17h-19zM12 10v4.5M12 17.5v.01', star: 'M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9-5.2-2.8-5.2 2.8 1-5.9-4.3-4.1 5.9-.8z',
  split: 'M4 5h16v14H4zM12 5v14', download: 'M12 4v11M7 10l5 5 5-5M5 20h14', spark: 'M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM19 16l.8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8z',
  menu: 'M5 12h.01M12 12h.01M19 12h.01', side: 'M4 5h16v14H4zM9 5v14', plus: 'M12 5v14M5 12h14',
  speaker: 'M4 9.5h3.5L12 6v12l-4.5-3.5H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11', mute: 'M4 9.5h3.5L12 6v12l-4.5-3.5H4zM16 10l5 5M21 10l-5 5',
  moon: 'M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z', pin: 'M9 4h6l-1 6 3 3H7l3-3zM12 13v7', globe: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18',
  folder: 'M3 6.5h6l2 2h10V19H3z', code: 'M8 8l-4 4 4 4M16 8l4 4-4 4M13.5 5l-3 14', book: 'M5 4.5h9a4 4 0 0 1 4 4V20H9a4 4 0 0 1-4-4z',
  trash: 'M5 7h14M10 7V4.5h4V7M7 7l1 13h8l1-13', edit: 'M4 20h4L19 9l-4-4L4 16z', search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4',
  chev: 'M9 6l6 6-6 6', chevd: 'M6 9l6 6 6-6', up: 'M6 15l6-6 6 6', copy: 'M8 8h11v11H8zM5 16V5h11', ext: 'M14 4h6v6M20 4l-9 9M18 14v6H4V6h6',
  shield: 'M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z', cpu: 'M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4',
  rec: 'M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10z', eye: 'M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z',
  stop: 'M6 6l12 12M18 6L6 18', sliders: 'M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0M16 4v4M10 10v4M18 16v4',
  user: 'M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 20c1.5-4 4.5-6 8-6s6.5 2 8 6', grid: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
};

/** @param {string} name @returns {SVGElement} */
function icon(name) {
  const NS = 'http://www.w3.org/2000/svg';
  const s = document.createElementNS(NS, 'svg');
  s.setAttribute('viewBox', '0 0 24 24');
  s.setAttribute('class', 'i');
  s.setAttribute('aria-hidden', 'true');
  const p = document.createElementNS(NS, 'path');
  p.setAttribute('d', /** @type {any} */ (ICONS)[name] || ICONS.globe);
  if (name === 'menu') p.setAttribute('stroke-width', '3');
  if (name === 'rec') p.setAttribute('fill', 'currentColor');
  s.append(p);
  return s;
}

/** @param {string} sel @returns {HTMLElement} */
function $(sel) { return /** @type {HTMLElement} */ (document.querySelector(sel)); }

/** @param {string} key @param {Record<string,any>} [vars] */
function toast(key, vars) {
  const el = h('div', { class: 'toast', role: 'status', text: t(key, vars) });
  $('#layer').append(el);
  $('#live').textContent = el.textContent;
  setTimeout(() => el.remove(), 3200);
}

/** @param {any} e */
function errText(e) { return t(typeof e === 'string' ? e : 'brw.err.invalid'); }

/** @param {number|null|undefined} n */
function bytes(n) {
  if (n === null || n === undefined) return '—';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0, v = n;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return (i === 0 ? v.toFixed(0) : v.toFixed(v < 10 ? 1 : 0)) + ' ' + u[i];
}

/** @param {number} ms */
function when(ms) {
  const d = new Date(ms);
  return d.toLocaleString(SB_LANG === 'tr' ? 'tr-TR' : 'en-US', { dateStyle: 'medium', timeStyle: 'short' });
}

/** @param {string} url */
function hostOf(url) {
  try { return new URL(url).host; } catch { return url; }
}

/** @param {Tab} tab */
function tabTitle(tab) {
  if (tab.internal) return pageTitle(tab.internal);
  return tab.title || hostOf(tab.url) || t('tab.newTitle');
}

/** @param {string} p */
function pageTitle(p) {
  const m = { newtab: 'tab.newTitle', settings: 'set.title', history: 'hist.title', bookmarks: 'bmp.title', downloads: 'dl.title',
    tasks: 'tasks.title', permissions: 'perm.title', spaces: 'spaces.title', privacy: 'priv.title', about: 'menu.about' };
  return t(/** @type {any} */ (m)[p] || 'tab.newTitle');
}

// ── overlays (web views are hidden while a menu or dialog covers the content area) ──

function overlayChanged() { sendLayout(true); }

/**
 * @param {HTMLElement} el
 * @param {{dim?: boolean, onclose?: () => void}} [o]
 */
function openLayer(el, o = {}) {
  const scrim = h('div', { class: 'scrim' + (o.dim ? ' dim' : '') });
  const close = () => {
    if (!scrim.isConnected) return;
    scrim.remove(); el.remove();
    S.overlays = Math.max(0, S.overlays - 1);
    document.removeEventListener('keydown', esc, true);
    overlayChanged();
    if (o.onclose) o.onclose();
  };
  /** @param {KeyboardEvent} e */
  const esc = (e) => { if (e.key === 'Escape') { e.stopPropagation(); close(); } };
  scrim.addEventListener('mousedown', close);
  document.addEventListener('keydown', esc, true);
  $('#layer').append(scrim, el);
  S.overlays++;
  overlayChanged();
  return close;
}

/**
 * @param {number} x @param {number} y
 * @param {Array<{label?:string, icon?:string, kbd?:string, on?:()=>void, disabled?:boolean}|'-'>} items
 */
function menu(x, y, items) {
  const m = h('div', { class: 'menu', role: 'menu' });
  let close = () => {};
  for (const it of items) {
    if (it === '-') { m.append(h('hr')); continue; }
    const b = h('button', { role: 'menuitem', disabled: it.disabled, onclick: () => { close(); if (it.on) it.on(); } },
      it.icon ? icon(it.icon) : h('span', { class: 'i' }), h('span', { text: it.label || '' }), it.kbd ? h('span', { class: 'kbd', text: it.kbd }) : null);
    m.append(b);
  }
  m.addEventListener('keydown', (e) => {
    const bs = /** @type {HTMLElement[]} */ ([...m.querySelectorAll('button:not(:disabled)')]);
    const i = bs.indexOf(/** @type {HTMLElement} */ (document.activeElement));
    if (e.key === 'ArrowDown') { e.preventDefault(); bs[(i + 1) % bs.length]?.focus(); }
    if (e.key === 'ArrowUp') { e.preventDefault(); bs[(i - 1 + bs.length) % bs.length]?.focus(); }
  });
  close = openLayer(m);
  const r = m.getBoundingClientRect();
  m.style.left = Math.max(4, Math.min(x, innerWidth - r.width - 4)) + 'px';
  m.style.top = Math.max(4, Math.min(y, innerHeight - r.height - 4)) + 'px';
  /** @type {HTMLElement|null} */ (m.querySelector('button'))?.focus();
  return close;
}

/**
 * @param {string} title
 * @param {(body: HTMLElement, close: () => void) => void} build
 */
function dialog(title, build) {
  const d = h('div', { class: 'dialog', role: 'dialog', 'aria-modal': 'true', 'aria-label': title }, h('h2', { text: title }));
  const body = h('div');
  d.append(body);
  const close = openLayer(d, { dim: true });
  build(body, close);
  /** @type {HTMLElement|null} */ (d.querySelector('input,select,textarea,button.primary'))?.focus();
  return close;
}

/** @param {string} title @param {string} text @param {string} [okLabel] @returns {Promise<boolean>} */
function confirmBox(title, text, okLabel) {
  return new Promise((res) => {
    let done = false;
    dialog(title, (b, close) => {
      b.append(h('p', { text }), h('div', { class: 'actions' },
        h('button', { class: 'btn', text: t('f.cancel'), onclick: () => { close(); } }),
        h('button', { class: 'btn primary', text: okLabel || t('f.confirm'), onclick: () => { done = true; close(); res(true); } })));
      const obs = new MutationObserver(() => { if (!b.isConnected) { obs.disconnect(); if (!done) res(false); } });
      obs.observe(document.body, { childList: true, subtree: true });
    });
  });
}

/**
 * Form dialog with text fields and optional colour swatches.
 * @param {string} title
 * @param {Array<{k:string,label:string,value?:string,type?:string}>} fields
 * @param {{color?: string}} [o]
 * @returns {Promise<Record<string,string>|null>}
 */
function formBox(title, fields, o = {}) {
  return new Promise((res) => {
    let done = false;
    dialog(title, (b, close) => {
      /** @type {Record<string,HTMLInputElement>} */ const ins = {};
      let color = o.color || '';
      for (const f of fields) {
        const i = /** @type {HTMLInputElement} */ (h('input', { type: f.type || 'text', value: f.value || '', maxlength: 2048 }));
        ins[f.k] = i;
        b.append(h('label', { class: 'field' }, h('span', { text: f.label }), i));
      }
      if (o.color !== undefined) {
        const sw = h('div', { class: 'swatches', role: 'radiogroup', 'aria-label': t('f.color') });
        const paint = () => sw.querySelectorAll('.swatch').forEach((x) => x.classList.toggle('on', /** @type {HTMLElement} */ (x).dataset.c === color));
        for (const c of ['orange', 'slate', 'green', 'blue', 'violet', 'red', 'amber', 'teal']) {
          sw.append(h('button', { class: 'swatch c-' + c, 'data-c': c, role: 'radio', 'aria-label': t('color.' + c), title: t('color.' + c), onclick: () => { color = c; paint(); } }));
        }
        paint();
        b.append(h('div', { class: 'field' }, h('span', { text: t('f.color') }), sw));
      }
      const ok = () => {
        /** @type {Record<string,string>} */ const v = {};
        for (const k of Object.keys(ins)) v[k] = ins[k].value.trim();
        if (o.color !== undefined) v.color = color;
        done = true; close(); res(v);
      };
      b.addEventListener('keydown', (e) => { if (e.key === 'Enter' && /** @type {HTMLElement} */ (e.target).tagName === 'INPUT') ok(); });
      b.append(h('div', { class: 'actions' },
        h('button', { class: 'btn', text: t('f.cancel'), onclick: () => close() }),
        h('button', { class: 'btn primary', text: t('f.save'), onclick: ok })));
      const obs = new MutationObserver(() => { if (!b.isConnected) { obs.disconnect(); if (!done) res(null); } });
      obs.observe(document.body, { childList: true, subtree: true });
    });
  });
}

// ── host messages ──

WV.addEventListener('message', (/** @type {any} */ e) => {
  const m = e.data;
  if (!m || typeof m !== 'object') return;
  switch (m.t) {
    case 'reply': {
      const w = waits.get(m.id);
      if (w) { waits.delete(m.id); m.ok ? w.res(m.data) : w.rej(m.err); }
      break;
    }
    case 'settings': onSettings(m); break;
    case 'state': onState(m); break;
    case 'favicon': if (m.data) S.fav.set(m.id, m.data); else S.fav.delete(m.id); renderTabs(); break;
    case 'downloads': S.downloads = m.items || []; renderToolbar(); if (currentPage() === 'downloads') refreshPage(); break;
    case 'downloadStarted': toast('dl.started'); break;
    case 'notice': toast(m.key, m.why ? { why: t('keep.' + m.why) } : undefined); break;
    case 'prompt': permPrompt(m); break;
    case 'popupBlocked': popupBar(m); break;
    case 'cert': certBar(m); break;
    case 'recovery': recoveryBar(m); break;
    case 'focus': onFocus(m.what); break;
    case 'tasks': if (currentPage() === 'tasks') renderTasks(m.data); break;
    case 'ai': openAi(m.task, m.target); break;
    case 'systemTheme': S.systemDark = !!m.dark; applyTheme(); break;
  }
});

/** @param {any} m */
function onSettings(m) {
  const first = !S.settings;
  S.settings = m.value; S.profile = m.profile; S.private = m.private; S.profiles = m.profiles || [];
  S.version = m.version; S.runtime = m.runtime; S.test = m.test; S.downloadDir = m.downloadDir; S.engines = m.engines || [];
  if (typeof m.systemDark === 'boolean') S.systemDark = m.systemDark;
  setLang(S.settings.lang);
  applyTheme();
  $('#app').classList.toggle('layout-v', S.settings.layout === 'vertical');
  $('#app').classList.toggle('layout-h', S.settings.layout !== 'vertical');
  staticTexts();
  if (first) { loadSpaces(); loadBookmarks(); }
  renderAll();
  if (['settings', 'privacy', 'newtab'].includes(currentPage() || '')) refreshPage();
}

function applyTheme() {
  const th = S.settings ? S.settings.theme : 'system';
  const dark = th === 'dark' || (th === 'system' && S.systemDark);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  if (S.settings && S.settings.reducedMotion) document.documentElement.dataset.motion = 'reduced';
  else delete document.documentElement.dataset.motion;
}

/** @param {any} m */
function onState(m) {
  const prevActive = activeTab();
  S.st = m;
  $('#app').classList.toggle('bare', !!m.fullscreen);
  renderAll();
  const a = activeTab();
  if (a && (!prevActive || prevActive.id !== a.id || prevActive.url !== a.url)) {
    clearTabBars(prevActive ? prevActive.id : -1);
  }
}

// ── state helpers ──

/** @returns {Tab[]} */
function tabs() { return S.st.tabs || []; }
/** @returns {Tab|undefined} */
function activeTab() { return tabs().find((x) => x.id === S.st.active); }
/** @param {number} id */
function tabById(id) { return tabs().find((x) => x.id === id); }
function visibleTabs() {
  const sp = S.st.space;
  return tabs().filter((x) => sp === null || sp === undefined || x.space === sp || x.pinned);
}
/** @param {number|null} g */
function groupById(g) { return (S.st.groups || []).find((/** @type {any} */ x) => x.id === g); }

// ── rendering ──

function staticTexts() {
  const lbl = /** @type {Array<[string,string]>} */ ([['#b-back', 'nav.back'], ['#b-fwd', 'nav.forward'], ['#b-home', 'nav.home'],
    ['#b-star', 'bm.add'], ['#b-split', 'tab.split'], ['#b-dl', 'menu.downloads'], ['#b-ai', 'menu.ai'], ['#b-menu', 'menu.settings'], ['#b-side', 'side.collapse']]);
  for (const [sel, k] of lbl) { const b = $(sel); b.title = t(k); b.setAttribute('aria-label', t(k)); }
  /** @type {HTMLInputElement} */ ($('#addr')).placeholder = t('addr.placeholder');
  $('#addr').setAttribute('aria-label', t('addr.placeholder'));
  const pb = $('#private-badge');
  pb.hidden = !S.private; pb.textContent = t('app.private');
  $('#b-ai').hidden = !S.settings.aiPanel;
}

function renderAll() {
  if (!S.settings) return;
  renderTabs();
  renderToolbar();
  renderBar();
  renderPanes();
}

/** @param {Tab} tab @param {boolean} vertical */
function tabEl(tab, vertical) {
  const g = tab.group !== null ? groupById(tab.group) : null;
  const inPanes = (S.st.panes || []).includes(tab.id);
  const cls = ['tab', 'life-' + tab.life, tab.id === S.st.active ? 'active' : '', inPanes && tab.id !== S.st.active ? 'pane-other' : '',
    tab.pinned ? 'pinned' : '', g ? 'in-group c-' + g.color : ''].join(' ');
  const fav = h('span', { class: 'fav' });
  if (tab.loading) fav.append(h('span', { class: 'spin' }));
  else if (S.fav.has(tab.id) && !tab.internal) fav.append(h('img', { src: S.fav.get(tab.id), alt: '' }));
  else fav.append(icon(tab.internal ? (tab.internal === 'newtab' ? 'grid' : 'sliders') : 'globe'));
  const badges = [];
  if (tab.capturing) badges.push(h('span', { class: 'badge rec', title: t('tab.capturing') }, icon('rec')));
  if (tab.audible || tab.muted) badges.push(h('button', { class: 'badge', title: t(tab.muted ? 'tab.unmute' : 'tab.mute'), 'aria-label': t(tab.muted ? 'tab.unmute' : 'tab.mute'),
    onclick: (/** @type {Event} */ e) => { e.stopPropagation(); post({ t: 'mute', id: tab.id, on: !tab.muted }); } }, icon(tab.muted ? 'mute' : 'speaker')));
  if (!tab.internal && (tab.life === 'sleeping' || (tab.life === 'discarded' && tab.loaded))) badges.push(h('span', { class: 'badge', title: t('life.' + tab.life) }, icon('moon')));
  const title = tabTitle(tab);
  const lifeText = t('life.' + tab.life) + (tab.lowMemory ? ' · ' + t('life.lowMemory') : '');
  const el = h('div', {
    class: cls, role: 'tab', tabindex: tab.id === S.st.active ? '0' : '-1', 'aria-selected': String(tab.id === S.st.active),
    title: title + '\n' + (tab.internal ? '' : tab.url + '\n') + lifeText, draggable: 'true', 'data-id': String(tab.id),
    onclick: () => post({ t: 'activate', id: tab.id }),
    onauxclick: (/** @type {MouseEvent} */ e) => { if (e.button === 1) post({ t: 'close', id: tab.id }); },
    oncontextmenu: (/** @type {MouseEvent} */ e) => { e.preventDefault(); tabMenu(tab, e.clientX, e.clientY); },
    onkeydown: (/** @type {KeyboardEvent} */ e) => {
      if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); post({ t: 'activate', id: tab.id }); }
      if (e.key === 'Delete') post({ t: 'close', id: tab.id });
      if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) { const r = el.getBoundingClientRect(); tabMenu(tab, r.left, r.bottom); }
      const step = vertical ? ['ArrowUp', 'ArrowDown'] : ['ArrowLeft', 'ArrowRight'];
      if (step.includes(e.key)) {
        e.preventDefault();
        const strip = el.parentElement && el.parentElement.parentElement;
        if (!strip) return;
        const all = /** @type {HTMLElement[]} */ ([...strip.querySelectorAll('.tab')]);
        const i = all.indexOf(el);
        const n = all[i + (e.key === step[1] ? 1 : -1)];
        if (n) n.focus();
      }
    },
  }, fav, h('span', { class: 'title', text: title }), badges,
  h('button', { class: 'x', title: t('tab.close'), 'aria-label': t('tab.close'), tabindex: '-1', onclick: (/** @type {Event} */ e) => { e.stopPropagation(); post({ t: 'close', id: tab.id }); } }, icon('x')));
  dragTab(el, tab, vertical);
  return el;
}

let dragId = -1;
/** @param {HTMLElement} el @param {Tab} tab @param {boolean} vertical */
function dragTab(el, tab, vertical) {
  el.addEventListener('dragstart', (e) => { dragId = tab.id; el.classList.add('dragging'); e.dataTransfer?.setData('text/plain', ''); });
  el.addEventListener('dragend', () => { dragId = -1; el.classList.remove('dragging'); document.querySelectorAll('.drop-before').forEach((x) => x.classList.remove('drop-before')); });
  el.addEventListener('dragover', (e) => { if (dragId < 0 || dragId === tab.id) return; e.preventDefault(); el.classList.add('drop-before'); });
  el.addEventListener('dragleave', () => el.classList.remove('drop-before'));
  el.addEventListener('drop', (e) => {
    e.preventDefault(); el.classList.remove('drop-before');
    if (dragId < 0) return;
    const all = tabs();
    const from = all.findIndex((x) => x.id === dragId);
    let to = all.findIndex((x) => x.id === tab.id);
    if (from < to) to -= 1;
    post({ t: 'move', id: dragId, to: Math.max(0, to) });
    // dropping onto a grouped tab joins its group
    const moving = tabById(dragId);
    if (moving && moving.group !== tab.group) post({ t: 'setGroup', id: dragId, group: tab.group });
    void vertical;
  });
}

function renderTabs() {
  if (!S.settings) return;
  const vertical = S.settings.layout === 'vertical';
  const list = visibleTabs();
  if (!vertical) {
    const strip = $('#strip');
    const scroll = strip.scrollLeft;
    strip.replaceChildren();
    /** @type {number|null} */ let lastGroup = null;
    for (const tab of list) {
      const g = tab.group !== null ? groupById(tab.group) : null;
      if (g && g.id !== lastGroup) {
        strip.append(h('button', { class: 'gchip c-' + g.color, text: g.name || t('group.new'), 'aria-expanded': String(!g.collapsed),
          onclick: () => post({ t: 'groupCollapse', id: g.id, on: !g.collapsed }),
          oncontextmenu: (/** @type {MouseEvent} */ e) => { e.preventDefault(); groupMenu(g, e.clientX, e.clientY); } }));
      }
      lastGroup = g ? g.id : null;
      if (g && g.collapsed && tab.id !== S.st.active) continue;
      strip.append(tabEl(tab, false));
    }
    strip.append(h('button', { class: 'icon newtab-btn', title: t('tab.new') + ' (Ctrl+T)', 'aria-label': t('tab.new'), onclick: () => post({ t: 'newTab', url: null }) }, icon('plus')));
    strip.scrollLeft = scroll;
    const act = /** @type {HTMLElement|null} */ (strip.querySelector('.tab.active'));
    if (act) act.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  } else {
    renderSide(list);
  }
}

/** @param {Tab[]} list */
function renderSide(list) {
  const side = $('#side');
  const prevQ = /** @type {HTMLInputElement|null} */ (side.querySelector('input'));
  const q = prevQ ? prevQ.value : '';
  const hadFocus = prevQ && document.activeElement === prevQ;
  side.replaceChildren();
  $('#app').classList.toggle('side-collapsed', S.sideCollapsed);
  const search = /** @type {HTMLInputElement} */ (h('input', { type: 'search', placeholder: t('tab.search'), 'aria-label': t('tab.search'), value: q }));
  search.addEventListener('input', () => renderSide(visibleTabs()));
  side.append(h('div', { class: 'side-head' },
    h('button', { class: 'icon', title: t(S.sideCollapsed ? 'side.expand' : 'side.collapse'), 'aria-label': t(S.sideCollapsed ? 'side.expand' : 'side.collapse'),
      onclick: () => { S.sideCollapsed = !S.sideCollapsed; renderTabs(); } }, icon('side')), search));
  if (hadFocus) { search.focus(); search.setSelectionRange(q.length, q.length); }
  // spaces
  const sp = h('div', { class: 'spaces-row' });
  sp.append(h('button', { class: 'space-pill' + (S.st.space == null ? ' on' : ''), onclick: () => post({ t: 'space', id: null }) }, icon('grid'), h('span', { class: 'space-name', text: t('spaces.all') })));
  for (const s of S.spaces) {
    sp.append(h('button', { class: 'space-pill c-' + s.color + (S.st.space === s.id ? ' on' : ''), title: s.name, onclick: () => post({ t: 'space', id: s.id }) },
      h('span', { class: 'dot' }), h('span', { class: 'space-name', text: s.name })));
  }
  side.append(sp);
  const ql = q.trim().toLowerCase();
  const match = (/** @type {Tab} */ x) => !ql || tabTitle(x).toLowerCase().includes(ql) || x.url.toLowerCase().includes(ql);
  const pins = h('div', { class: 'pins', role: 'tablist' });
  for (const x of list.filter((x) => x.pinned && match(x))) pins.append(tabEl(x, true));
  if (pins.childElementCount) side.append(pins);
  const v = h('div', { class: 'vtabs', role: 'tablist', 'aria-orientation': 'vertical' });
  /** @type {number|null} */ let lastGroup = null;
  for (const x of list.filter((x) => !x.pinned && match(x))) {
    const g = x.group !== null ? groupById(x.group) : null;
    if (g && g.id !== lastGroup) {
      v.append(h('button', { class: 'vgroup c-' + g.color, 'aria-expanded': String(!g.collapsed), onclick: () => post({ t: 'groupCollapse', id: g.id, on: !g.collapsed }),
        oncontextmenu: (/** @type {MouseEvent} */ e) => { e.preventDefault(); groupMenu(g, e.clientX, e.clientY); } },
      icon(g.collapsed ? 'chev' : 'chevd'), h('span', { class: 'dot' }), h('span', { class: 'gname', text: g.name || t('group.new') })));
    }
    lastGroup = g ? g.id : null;
    if (g && g.collapsed && x.id !== S.st.active) continue;
    v.append(tabEl(x, true));
  }
  side.append(v);
  side.append(h('div', { class: 'side-foot' },
    h('button', { class: 'icon', title: t('tab.new') + ' (Ctrl+T)', 'aria-label': t('tab.new'), onclick: () => post({ t: 'newTab', url: null }) }, icon('plus')),
    h('button', { class: 'icon', title: t('menu.spaces'), 'aria-label': t('menu.spaces'), onclick: () => openPage('spaces') }, icon('folder'))));
}

function renderToolbar() {
  const a = activeTab();
  /** @type {HTMLButtonElement} */ ($('#b-back')).disabled = !(a && a.back);
  /** @type {HTMLButtonElement} */ ($('#b-fwd')).disabled = !(a && a.fwd);
  const rl = $('#b-reload');
  rl.replaceChildren(icon(a && a.loading ? 'stop' : 'reload'));
  rl.title = t(a && a.loading ? 'nav.stop' : 'nav.reload');
  rl.setAttribute('aria-label', rl.title);
  $('#b-dl').classList.toggle('on', S.downloads.some((d) => d.live));
  $('#b-split').classList.toggle('on', (S.st.panes || []).length === 2);
  $('#b-ai').classList.toggle('on', !$('#ai').hidden);
  $('#b-side').title = t(S.sideCollapsed ? 'side.expand' : 'side.collapse');
  renderAddress();
  const star = $('#b-star');
  const on = !!(a && !a.internal && S.bms.some((b) => !b.folder && b.url === a.url));
  star.classList.toggle('on', on);
  star.title = t(on ? 'bm.remove' : 'bm.add') + ' (Ctrl+D)';
  star.hidden = !a || !!a.internal;
}

function renderAddress() {
  const omni = $('#omni');
  const view = $('#addr-view');
  const sec = $('#sec');
  const a = activeTab();
  const shown = S.st.shown;
  view.replaceChildren();
  sec.replaceChildren();
  sec.className = 'sec';
  if (!a) return;
  if (a.internal) {
    sec.append(icon('shield'), h('span', { class: 'lbl', text: 'S Browser' }));
    sec.title = t('addr.internal');
    view.append(h('span', { class: 'rest', text: pageTitle(a.internal) }));
  } else if (shown) {
    if (a.cert) { sec.classList.add('bad'); sec.append(icon('warn')); sec.title = t('addr.certError'); }
    else if (shown.https) { sec.append(icon('lock')); sec.title = t('addr.https'); }
    else if (shown.scheme === 'http') { sec.classList.add('warn'); sec.append(icon('warn')); sec.title = t('addr.http'); }
    else { sec.append(icon('globe')); sec.title = shown.scheme; }
    if (shown.warning) { sec.classList.add('warn'); sec.title += '\n' + t(shown.warning === 'credentials' ? 'addr.warnCreds' : 'addr.warnIdn'); }
    // the real top-level address from the engine; the host part is emphasised so look-alike paths stand out
    if (!shown.https) view.append(h('span', { class: 'scheme', text: shown.scheme + '://' }));
    view.append(h('span', { class: 'host', text: shown.host }), h('span', { class: 'rest', text: shown.rest === '/' ? '' : shown.rest }));
  } else {
    view.append(h('span', { class: 'rest', text: a.url }));
  }
  sec.setAttribute('aria-label', sec.title);
  const input = /** @type {HTMLInputElement} */ ($('#addr'));
  if (!omni.classList.contains('editing')) input.value = a.internal === 'newtab' ? '' : (a.internal ? '' : a.url);
}

function renderBar() {
  const bar = $('#bar');
  const items = S.bms.filter((b) => b.bar && !b.folder);
  bar.hidden = items.length === 0;
  bar.replaceChildren(...items.slice(0, 40).map((b) => h('button', { title: b.title + '\n' + b.url, onclick: () => post({ t: 'go', input: b.url, newTab: false }),
    onauxclick: (/** @type {MouseEvent} */ e) => { if (e.button === 1) post({ t: 'newTab', url: b.url }); } }, icon('star'), h('span', { text: b.title || hostOf(b.url) }))));
}

// ── panes and internal pages ──

/** @type {Array<{key:string, page:string|null}>} */
const paneState = [{ key: '', page: null }, { key: '', page: null }];

/** @returns {string|null} internal page shown in the focused pane */
function currentPage() {
  const a = activeTab();
  return a && a.internal ? a.internal : null;
}

function renderPanes() {
  const panes = S.st.panes || [];
  const split = panes.length === 2;
  $('#pane1').hidden = !split;
  $('#divider').hidden = !split;
  for (let i = 0; i < 2; i++) {
    const el = $('#pane' + i);
    const id = panes[i];
    const tab = id !== undefined ? tabById(id) : undefined;
    el.classList.toggle('focus-ring', split && i === S.st.focusPane);
    const page = tab && tab.internal ? tab.internal : null;
    const key = tab ? tab.id + '|' + (page || 'web') + '|' + (page ? '' : tab.life) : '';
    if (paneState[i].key !== key) {
      if (paneState[i].page === 'tasks' && page !== 'tasks') post({ t: 'tasks', open: false });
      paneState[i] = { key, page };
      el.replaceChildren();
      if (tab && page) buildPage(el, page, tab);
      else if (tab && tab.life === 'crashed') el.append(blank('crash.title', 'crash.body', 'crash.reload', () => post({ t: 'nav', act: 'reload' })));
      else if (tab && (tab.life === 'discarded') && !tab.loading) el.append(blank('disc.title', 'disc.body', 'tab.wake', () => post({ t: 'activate', id: tab.id })));
      if (page === 'tasks') post({ t: 'tasks', open: true });
    } else if (page === 'newtab') {
      updateNtpMemory(el);
    }
  }
  sendLayout(false);
}

/** @param {string} title @param {string} body @param {string} act @param {() => void} on */
function blank(title, body, act, on) {
  return h('div', { class: 'blank-state' }, h('div', null, h('h2', { text: t(title) }), h('p', { text: t(body) }), h('button', { class: 'btn primary', text: t(act), onclick: on })));
}

function refreshPage() {
  for (let i = 0; i < 2; i++) if (paneState[i].page) paneState[i].key = '';
  renderPanes();
}

/** @param {string} page */
function openPage(page) { post({ t: 'go', input: 's-browser://' + page, newTab: false }); }

/** @param {HTMLElement} el @param {string} page @param {Tab} tab */
function buildPage(el, page, tab) {
  const fn = /** @type {any} */ ({ newtab: pageNtp, history: pageHistory, bookmarks: pageBookmarks, downloads: pageDownloads, settings: pageSettings,
    permissions: pagePerms, privacy: pagePrivacy, tasks: pageTasks, spaces: pageSpaces, about: pageAbout })[page];
  if (fn) fn(el, tab);
}

// layout reporting: the host places web views exactly over the pane rectangles (CSS pixels × dpr)
let lastLayout = '';
/** @param {boolean} force */
function sendLayout(force) {
  const panes = S.st.panes || [];
  const rects = [];
  for (let i = 0; i < Math.max(1, panes.length); i++) {
    const r = $('#pane' + i).getBoundingClientRect();
    rects.push({ x: r.left, y: r.top, w: r.width, h: r.height });
  }
  const m = { t: 'layout', panes: rects, dpr: window.devicePixelRatio || 1, overlay: S.overlays > 0, bare: !!S.st.fullscreen };
  const s = JSON.stringify(m);
  if (force || s !== lastLayout) { lastLayout = s; post(m); }
}
new ResizeObserver(() => sendLayout(false)).observe($('#content'));
window.addEventListener('resize', () => sendLayout(false));
matchMedia('(resolution: 1dppx)').addEventListener?.('change', () => sendLayout(true));

// split divider
(() => {
  const d = $('#divider');
  d.addEventListener('pointerdown', (e) => {
    d.setPointerCapture(e.pointerId); d.classList.add('drag');
    S.overlays++; sendLayout(true);
    const c = $('#content').getBoundingClientRect();
    /** @param {PointerEvent} ev */
    const move = (ev) => {
      const f = Math.min(0.85, Math.max(0.15, (ev.clientX - c.left) / c.width));
      $('#pane0').style.flex = f + ' 1 0';
      $('#pane1').style.flex = (1 - f) + ' 1 0';
    };
    const up = () => { d.removeEventListener('pointermove', move); d.removeEventListener('pointerup', up); d.classList.remove('drag'); S.overlays--; sendLayout(true); };
    d.addEventListener('pointermove', move); d.addEventListener('pointerup', up);
  });
})();
for (let i = 0; i < 2; i++) $('#pane' + i).addEventListener('mousedown', () => { if ((S.st.panes || []).length === 2 && S.st.focusPane !== i) post({ t: 'focusPane', i }); });

// ── address bar ──

const addr = /** @type {HTMLInputElement} */ ($('#addr'));
/** @type {{close:()=>void, el:HTMLElement, items:any[], sel:number}|null} */
let sugg = null;
function startEdit() {
  $('#omni').classList.add('editing');
  addr.focus(); addr.select();
}
$('#addr-view').addEventListener('mousedown', (e) => { e.preventDefault(); startEdit(); });
addr.addEventListener('focus', () => $('#omni').classList.add('editing'));
addr.addEventListener('blur', () => { setTimeout(() => { if (document.activeElement !== addr) { $('#omni').classList.remove('editing'); closeSugg(); renderAddress(); } }, 120); });
let suggSeq = 0;
addr.addEventListener('input', async () => {
  const text = addr.value;
  const seq = ++suggSeq;
  if (!text.trim()) { closeSugg(); return; }
  let r;
  try { r = await req({ k: 'suggest', text }); } catch { return; }
  if (seq !== suggSeq) return;
  showSugg(text, r);
});
addr.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    const pick = sugg && sugg.sel > 0 ? sugg.items[sugg.sel] : null;
    const input = pick ? pick.url : addr.value;
    if (!input.trim()) return;
    post({ t: 'go', input, newTab: e.altKey });
    closeSugg(); addr.blur();
  } else if (e.key === 'Escape') {
    closeSugg(); addr.blur();
  } else if (sugg && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
    e.preventDefault();
    sugg.sel = (sugg.sel + (e.key === 'ArrowDown' ? 1 : -1) + sugg.items.length) % sugg.items.length;
    paintSugg();
  }
});
function closeSugg() { if (sugg) { const c = sugg.close; sugg = null; c(); } }
/** @param {string} text @param {any} r */
function showSugg(text, r) {
  const items = [];
  const typed = r.typed || {};
  if (typed.kind === 'go') items.push({ url: typed.value, title: typed.value, kind: 'go' });
  else if (typed.kind === 'search') items.push({ url: text, title: text, kind: 'search' });
  else if (typed.kind === 'internal') items.push({ url: 's-browser://' + typed.value, title: pageTitle(typed.value), kind: 'internal' });
  else if (typed.kind === 'refused') items.push({ url: text, title: t(typed.value), kind: 'refused' });
  for (const s of (r.items || [])) items.push({ url: s.url, title: s.title || s.url, kind: s.bookmark ? 'bookmark' : 'history' });
  if (!sugg) {
    const el = h('div', { class: 'sugg', role: 'listbox' });
    const omni = $('#omni').getBoundingClientRect();
    el.style.left = omni.left + 'px'; el.style.top = (omni.bottom + 4) + 'px'; el.style.width = omni.width + 'px';
    // the list sits in the layer but focus stays in the address field
    const scrim = h('div', { class: 'scrim', onmousedown: (/** @type {Event} */ e) => { e.preventDefault(); closeSugg(); addr.blur(); } });
    $('#layer').append(scrim, el);
    S.overlays++; overlayChanged();
    sugg = { el, items, sel: 0, close: () => { scrim.remove(); el.remove(); S.overlays = Math.max(0, S.overlays - 1); overlayChanged(); } };
  }
  sugg.items = items; sugg.sel = 0;
  paintSugg();
}
function paintSugg() {
  if (!sugg) return;
  const s = sugg;
  s.el.replaceChildren();
  s.items.forEach((it, i) => {
    const ic = it.kind === 'search' ? 'search' : it.kind === 'bookmark' ? 'star' : it.kind === 'internal' ? 'shield' : it.kind === 'refused' ? 'warn' : 'globe';
    const label = it.kind === 'search' ? t('addr.search', { engine: engineName(S.settings.engine) }) : it.url;
    s.el.append(h('button', { class: i === s.sel ? 'sel' : '', role: 'option', 'aria-selected': String(i === s.sel), disabled: it.kind === 'refused',
      onmousedown: (/** @type {Event} */ e) => { e.preventDefault(); post({ t: 'go', input: it.url, newTab: false }); closeSugg(); addr.blur(); } },
    icon(ic), h('span', { class: 't', text: it.title }), h('span', { class: 'u', text: label })));
  });
  s.el.append(h('div', { class: 'note', text: t('addr.searchNote') }));
}
/** @param {string} e */
function engineName(e) {
  return /** @type {any} */ ({ duckDuckGo: 'DuckDuckGo', google: 'Google', bing: 'Bing', brave: 'Brave Search', startpage: 'Startpage', ecosia: 'Ecosia' })[e] || e;
}

$('#sec').addEventListener('click', () => {
  const a = activeTab();
  if (!a) return;
  const r = $('#sec').getBoundingClientRect();
  const lines = [];
  if (a.internal) lines.push(t('addr.internal'));
  else {
    lines.push(a.cert ? t('addr.certError') : S.st.shown && S.st.shown.https ? t('addr.https') : t('addr.http'));
    if (S.st.shown && S.st.shown.warning) lines.push(t(S.st.shown.warning === 'credentials' ? 'addr.warnCreds' : 'addr.warnIdn'));
  }
  const m = h('div', { class: 'menu', role: 'dialog' }, ...lines.map((l) => h('p', { class: 'note', text: l })));
  if (!a.internal) {
    m.append(h('hr'),
      h('button', { onclick: () => { navigator.clipboard.writeText(a.url).then(() => toast('addr.copied')); close(); } }, icon('copy'), h('span', { text: t('addr.copy') })),
      h('button', { onclick: () => { close(); openPage('permissions'); } }, icon('sliders'), h('span', { text: t('menu.permissions') })));
  }
  const close = openLayer(m);
  m.style.left = r.left + 'px'; m.style.top = (r.bottom + 6) + 'px';
});

// ── toolbar buttons ──

$('#b-back').addEventListener('click', () => post({ t: 'nav', act: 'back' }));
$('#b-fwd').addEventListener('click', () => post({ t: 'nav', act: 'forward' }));
$('#b-reload').addEventListener('click', (e) => {
  const a = activeTab();
  post({ t: 'nav', act: a && a.loading ? 'stop' : (/** @type {MouseEvent} */ (e).shiftKey ? 'hardReload' : 'reload') });
});
$('#b-home').addEventListener('click', () => post({ t: 'nav', act: 'home' }));
$('#b-star').addEventListener('click', () => toggleBookmark());
$('#b-dl').addEventListener('click', () => openPage('downloads'));
$('#b-ai').addEventListener('click', () => { if ($('#ai').hidden) openAi(); else closeAi(); });
$('#b-side').addEventListener('click', () => { S.sideCollapsed = !S.sideCollapsed; renderTabs(); });
$('#b-split').addEventListener('click', (e) => {
  const r = /** @type {HTMLElement} */ (e.currentTarget).getBoundingClientRect();
  if ((S.st.panes || []).length === 2) {
    menu(r.left, r.bottom + 4, [{ label: t('menu.swap'), icon: 'split', on: () => post({ t: 'swap' }) }, { label: t('menu.unsplit'), icon: 'x', on: () => post({ t: 'unsplit' }) }]);
  } else {
    const a = activeTab();
    const others = visibleTabs().filter((x) => !a || x.id !== a.id);
    if (!a || others.length === 0) { post({ t: 'newTab', url: null }); return; }
    menu(r.left, r.bottom + 4, [{ label: t('split.pick'), disabled: true }, '-',
      ...others.slice(0, 30).map((x) => ({ label: tabTitle(x), icon: 'globe', on: () => post({ t: 'split', a: a.id, b: x.id }) }))]);
  }
});
$('#b-menu').addEventListener('click', (e) => {
  const r = /** @type {HTMLElement} */ (e.currentTarget).getBoundingClientRect();
  const v = S.settings.layout === 'vertical';
  menu(r.right - 260, r.bottom + 4, [
    { label: t('tab.new'), icon: 'plus', kbd: 'Ctrl+T', on: () => post({ t: 'newTab', url: null }) },
    { label: t('menu.newWindow'), icon: 'ext', on: () => post({ t: 'window', private: false, profile: S.profile === 'private' ? null : S.profile }) },
    { label: t('menu.newPrivate'), icon: 'eye', kbd: 'Ctrl+Shift+N', on: () => post({ t: 'window', private: true, profile: null }) },
    { label: t('tab.reopen'), icon: 'reload', kbd: 'Ctrl+Shift+T', disabled: !S.st.closed, on: () => post({ t: 'reopen' }) },
    '-',
    { label: t('menu.history'), icon: 'reload', kbd: 'Ctrl+H', on: () => openPage('history') },
    { label: t('menu.bookmarks'), icon: 'star', on: () => openPage('bookmarks') },
    { label: t('menu.downloads'), icon: 'download', kbd: 'Ctrl+J', on: () => openPage('downloads') },
    { label: t('menu.spaces'), icon: 'folder', on: () => openPage('spaces') },
    '-',
    { label: t(v ? 'menu.layoutH' : 'menu.layoutV'), icon: 'side', on: () => saveSettings({ layout: v ? 'horizontal' : 'vertical' }) },
    { label: t('menu.fullscreen'), icon: 'grid', kbd: 'F11', on: () => post({ t: 'fullscreen' }) },
    { label: t('menu.devtools'), icon: 'code', kbd: 'F12', disabled: !S.settings.devtools, on: () => post({ t: 'devTools' }) },
    { label: t('menu.tasks'), icon: 'cpu', kbd: 'Shift+Esc', on: () => openPage('tasks') },
    '-',
    { label: t('menu.privacy'), icon: 'shield', on: () => openPage('privacy') },
    { label: t('menu.settings'), icon: 'sliders', on: () => openPage('settings') },
    { label: t('menu.about'), icon: 'shield', on: () => openPage('about') },
  ]);
});

/** @param {Tab} tab @param {number} x @param {number} y */
function tabMenu(tab, x, y) {
  const a = activeTab();
  const spaceItems = S.spaces.map((s) => ({ label: t('tab.toSpace') + ': ' + s.name, icon: 'folder', on: () => post({ t: 'setSpace', id: tab.id, space: s.id }) }));
  menu(x, y, [
    { label: t('tab.new'), icon: 'plus', on: () => post({ t: 'newTab', url: null }) },
    { label: t('tab.duplicate'), icon: 'copy', on: () => post({ t: 'duplicate', id: tab.id }) },
    { label: t(tab.pinned ? 'tab.unpin' : 'tab.pin'), icon: 'pin', on: () => post({ t: 'pin', id: tab.id, on: !tab.pinned }) },
    { label: t(tab.muted ? 'tab.unmute' : 'tab.mute'), icon: tab.muted ? 'speaker' : 'mute', on: () => post({ t: 'mute', id: tab.id, on: !tab.muted }) },
    { label: t('tab.split'), icon: 'split', disabled: !a || a.id === tab.id, on: () => a && post({ t: 'split', a: a.id, b: tab.id }) },
    '-',
    { label: t('tab.group'), icon: 'plus', on: async () => {
      const v = await formBox(t('group.new'), [{ k: 'name', label: t('group.name') }], { color: 'orange' });
      if (v) post({ t: 'groupNew', ids: [tab.id], name: v.name, color: v.color || 'orange' });
    } },
    ...(S.st.groups || []).filter((/** @type {any} */ g) => g.id !== tab.group).map((/** @type {any} */ g) => ({ label: '→ ' + (g.name || t('group.new')), icon: 'chev', on: () => post({ t: 'setGroup', id: tab.id, group: g.id }) })),
    ...(tab.group !== null ? [{ label: t('tab.ungroupTab'), icon: 'x', on: () => post({ t: 'setGroup', id: tab.id, group: null }) }] : []),
    ...spaceItems,
    ...(tab.space !== null ? [{ label: t('spaces.all'), icon: 'grid', on: () => post({ t: 'setSpace', id: tab.id, space: null }) }] : []),
    '-',
    { label: t('tab.sleep'), icon: 'moon', disabled: tab.internal !== null || tab.life === 'sleeping' || tab.life === 'discarded' || (S.st.panes || []).includes(tab.id), on: () => post({ t: 'sleep', id: tab.id }) },
    { label: t('tab.wake'), icon: 'reload', disabled: tab.life !== 'sleeping', on: () => post({ t: 'wake', id: tab.id }) },
    { label: t('tab.discard'), icon: 'trash', disabled: tab.internal !== null || tab.life === 'discarded' || (S.st.panes || []).includes(tab.id), on: () => post({ t: 'discard', id: tab.id }) },
    { label: t(tab.keepAwake ? 'tab.allowSleep' : 'tab.keepAwake'), icon: 'eye', on: () => post({ t: 'keepAwake', id: tab.id, on: !tab.keepAwake }) },
    '-',
    { label: t('tab.close'), icon: 'x', kbd: 'Ctrl+W', on: () => post({ t: 'close', id: tab.id }) },
    { label: t('tab.closeOthers'), on: () => post({ t: 'closeOthers', id: tab.id }) },
    { label: t('tab.closeRight'), on: () => post({ t: 'closeRight', id: tab.id }) },
  ]);
}

/** @param {any} g @param {number} x @param {number} y */
function groupMenu(g, x, y) {
  menu(x, y, [
    { label: t('group.rename'), icon: 'edit', on: async () => {
      const v = await formBox(t('group.rename'), [{ k: 'name', label: t('group.name'), value: g.name }], { color: g.color });
      if (v) post({ t: 'groupEdit', id: g.id, name: v.name, color: v.color || g.color });
    } },
    { label: t(g.collapsed ? 'group.expand' : 'group.collapse'), icon: g.collapsed ? 'chevd' : 'up', on: () => post({ t: 'groupCollapse', id: g.id, on: !g.collapsed }) },
    { label: t('group.ungroup'), icon: 'x', on: () => post({ t: 'ungroup', id: g.id }) },
  ]);
}

/** @param {string} what */
function onFocus(what) {
  if (what === 'address') startEdit();
  else if (what === 'bookmark') toggleBookmark();
  else if (what === 'tabSearch') tabSearch();
}

async function toggleBookmark() {
  const a = activeTab();
  if (!a || a.internal) return;
  try {
    const r = await req({ k: 'bookmarkToggle', url: a.url, title: a.title || hostOf(a.url) });
    toast(r.bookmarked ? 'bm.added' : 'bm.removed');
    await loadBookmarks();
  } catch (e) { toast(errText(e)); }
}

function tabSearch() {
  dialog(t('tab.search'), (b, close) => {
    const q = /** @type {HTMLInputElement} */ (h('input', { type: 'search', 'aria-label': t('tab.search') }));
    const list = h('div', { class: 'list' });
    let sel = 0;
    /** @type {Tab[]} */ let found = [];
    const paint = () => {
      const s = q.value.trim().toLowerCase();
      found = tabs().filter((x) => !s || tabTitle(x).toLowerCase().includes(s) || x.url.toLowerCase().includes(s)).slice(0, 50);
      sel = Math.min(sel, Math.max(0, found.length - 1));
      list.replaceChildren(...found.map((x, i) => h('button', { class: 'item' + (i === sel ? ' sel' : ''), onclick: () => { close(); post({ t: 'activate', id: x.id }); } },
        h('span', { class: 'main' }, h('span', { text: tabTitle(x) }), h('span', { class: 'sub', text: x.internal ? '' : x.url + ' · ' + t('life.' + x.life) })))));
      list.querySelectorAll('.item').forEach((el, i) => { /** @type {HTMLElement} */ (el).style.background = i === sel ? 'var(--s-selection-bg)' : ''; });
    };
    q.addEventListener('input', () => { sel = 0; paint(); });
    q.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown') { e.preventDefault(); sel = Math.min(found.length - 1, sel + 1); paint(); }
      if (e.key === 'ArrowUp') { e.preventDefault(); sel = Math.max(0, sel - 1); paint(); }
      if (e.key === 'Enter' && found[sel]) { close(); post({ t: 'activate', id: found[sel].id }); }
    });
    b.append(q, list);
    paint();
  });
}

/** @param {Record<string, any>} patch */
function saveSettings(patch) {
  const v = Object.assign({}, S.settings, patch);
  post({ t: 'settings', value: v });
}

// ── infobars (permission prompts, blocked pop-ups, certificate errors, recovery) ──

/** @type {Map<string, {el: HTMLElement, tab: number}>} */
const bars = new Map();
/** @param {string} key @param {number} tab @param {HTMLElement} el */
function addBar(key, tab, el) {
  removeBar(key);
  bars.set(key, { el, tab });
  $('#infobars').append(el);
  sendLayout(false);
}
/** @param {string} key */
function removeBar(key) { const b = bars.get(key); if (b) { b.el.remove(); bars.delete(key); sendLayout(false); } }
/** @param {number} tab */
function clearTabBars(tab) { for (const [k, b] of [...bars]) if (b.tab === tab && !k.startsWith('prompt:')) removeBar(k); }

/** @param {any} m */
function permPrompt(m) {
  const key = 'prompt:' + m.id;
  const remember = /** @type {HTMLInputElement} */ (h('input', { type: 'checkbox' }));
  const what = t('perm.k.' + m.kind);
  const done = (/** @type {boolean} */ allow) => { post({ t: 'promptReply', id: m.id, allow, remember: !m.private && remember.checked }); removeBar(key); };
  addBar(key, m.tab, h('div', { class: 'infobar', role: 'alertdialog', 'aria-label': what },
    icon('shield'), h('span', { class: 'msg' }, h('strong', { text: m.host || m.origin }), ' — ', what),
    m.private ? h('span', { class: 'note', text: t('perm.privateNote') }) : h('label', null, remember, t('perm.remember')),
    m.kind === 'microphone' ? h('span', { class: 'note', text: t('perm.voiceNote') }) : null,
    h('button', { class: 'btn', text: t('perm.block'), onclick: () => done(false) }),
    h('button', { class: 'btn primary', text: t('perm.allow'), onclick: () => done(true) })));
}

/** @param {any} m */
function popupBar(m) {
  const key = 'popup:' + m.id;
  addBar(key, m.id, h('div', { class: 'infobar' }, icon('shield'), h('span', { class: 'msg', text: t('popup.blocked', { origin: m.origin }) }),
    h('button', { class: 'btn sm', text: t('popup.allow'), onclick: async () => {
      try { await req({ k: 'permSet', origin: m.origin, kind: 'popups', decision: 'allow' }); } catch (e) { toast(errText(e)); }
      removeBar(key);
    } }),
    h('button', { class: 'icon', 'aria-label': t('f.close'), onclick: () => removeBar(key) }, icon('x'))));
}

/** @param {any} m */
function certBar(m) {
  const key = 'cert:' + m.id;
  addBar(key, m.id, h('div', { class: 'infobar err', role: 'alert' }, icon('warn'),
    h('span', { class: 'msg' }, h('strong', { text: t('cert.title') }), ' — ', t('cert.body', { host: m.host || '' })),
    h('button', { class: 'icon', 'aria-label': t('f.close'), onclick: () => removeBar(key) }, icon('x'))));
}

/** @param {any} m */
function recoveryBar(m) {
  const key = 'recovery';
  const done = (/** @type {boolean} */ restore, /** @type {boolean} */ skip) => { post({ t: 'recovery', restore, skipLast: skip }); removeBar(key); };
  addBar(key, -1, h('div', { class: 'infobar warn', role: 'alert' }, icon('warn'), h('span', { class: 'msg', text: t('rec.loop', { n: m.tabs }) }),
    h('button', { class: 'btn sm', text: t('rec.ignore'), onclick: () => done(false, false) }),
    h('button', { class: 'btn sm', text: t('rec.skip'), onclick: () => done(true, true) }),
    h('button', { class: 'btn sm primary', text: t('rec.restore'), onclick: () => done(true, false) })));
}

// ── data caches ──

async function loadSpaces() { try { S.spaces = await req({ k: 'spaces' }); } catch { S.spaces = []; } renderTabs(); }
async function loadBookmarks() { try { S.bms = await req({ k: 'bookmarkAll' }); } catch { S.bms = []; } renderBar(); renderToolbar(); }

// ── new tab page ──

/** @param {HTMLElement} el */
function pageNtp(el) {
  const n = S.settings.ntp;
  const root = h('div', { class: 'ntp' });
  root.append(h('div', { class: 'logo' }, h('img', { src: '/logo.svg', alt: '' }), h('span', { text: 'S Browser' })));
  const search = /** @type {HTMLInputElement} */ (h('input', { class: 'search', type: 'search', placeholder: t('ntp.search'), 'aria-label': t('ntp.search') }));
  search.addEventListener('keydown', (e) => { if (e.key === 'Enter' && search.value.trim()) post({ t: 'go', input: search.value, newTab: false }); });
  root.append(search);
  if (n.favorites) root.append(ntpTiles());
  if (n.continueBrowsing) root.append(ntpContinue());
  if (n.recent) root.append(ntpRecent());
  if (n.spaces && S.spaces.length) {
    root.append(h('section', { class: 'ntp-sec' }, h('h3', { text: t('ntp.spaces') }), h('div', { class: 'chips' },
      ...S.spaces.map((s) => h('button', { class: 'space-pill c-' + s.color, onclick: () => post({ t: 'space', id: s.id }) }, h('span', { class: 'dot' }), h('span', { text: s.name }))))));
  }
  if (n.notes) root.append(ntpNotes());
  if (n.assistant && S.settings.aiPanel) root.append(h('section', { class: 'ntp-sec' }, h('button', { class: 'btn', onclick: () => openAi('ask') }, icon('spark'), ' ', t('ntp.assistant'))));
  if (n.memory) root.append(h('section', { class: 'ntp-sec mem' }));
  root.append(h('div', { class: 'row' }, h('span', { class: 'spacer' }), h('button', { class: 'btn sm', text: t('ntp.customize'), onclick: () => openPage('settings') })));
  el.append(root);
  updateNtpMemory(el);
  setTimeout(() => search.focus(), 0);
}

/** @param {HTMLElement} el */
function updateNtpMemory(el) {
  const sec = el.querySelector('.mem');
  if (!sec) return;
  const all = tabs();
  const live = all.filter((x) => x.life === 'active' || x.life === 'background').length;
  sec.replaceChildren(h('h3', { text: t('ntp.memory') + ' · ' + t('mem.m.' + S.settings.saver.mode) }),
    h('div', { class: 'mem-line' }, h('span', { class: 'livedot' }), t('ntp.memoryLine', { live, sleeping: all.filter((x) => x.life === 'sleeping').length, discarded: all.filter((x) => x.life === 'discarded' && x.loaded).length })));
}

function ntpTiles() {
  const sec = h('section', { class: 'ntp-sec' }, h('h3', { text: t('ntp.favorites') }));
  const grid = h('div', { class: 'tiles' });
  sec.append(grid);
  const load = async () => {
    /** @type {any[]} */ let items = [];
    try { items = await req({ k: 'tiles' }); } catch { /* shown empty */ }
    grid.replaceChildren();
    let drag = -1;
    for (const it of items) {
      const tile = h('div', { class: 'tile', draggable: 'true' },
        h('button', { class: 'mono', 'aria-label': it.title || it.url, onclick: () => post({ t: 'go', input: it.url, newTab: false }) }, (it.title || hostOf(it.url)).slice(0, 1).toUpperCase()),
        h('span', { class: 'tt', text: it.title || hostOf(it.url) }),
        h('button', { class: 'icon edit', 'aria-label': t('f.edit'), onclick: () => editTile(it) }, icon('edit')));
      tile.addEventListener('dragstart', () => { drag = it.id; });
      tile.addEventListener('dragover', (e) => { if (drag !== it.id) { e.preventDefault(); tile.classList.add('drop-before'); } });
      tile.addEventListener('dragleave', () => tile.classList.remove('drop-before'));
      tile.addEventListener('drop', async (e) => {
        e.preventDefault(); tile.classList.remove('drop-before');
        const ids = items.map((x) => x.id).filter((x) => x !== drag);
        ids.splice(ids.indexOf(it.id), 0, drag);
        try { await req({ k: 'tileOrder', ids }); } catch (er) { toast(errText(er)); }
        load();
      });
      grid.append(tile);
    }
    grid.append(h('div', { class: 'tile' }, h('button', { class: 'mono', 'aria-label': t('ntp.addFavorite'), onclick: () => editTile(null) }, icon('plus')), h('span', { class: 'tt', text: t('ntp.addFavorite') })));
  };
  /** @param {any} it */
  const editTile = async (it) => {
    const v = await formBox(t(it ? 'f.edit' : 'ntp.addFavorite'), [{ k: 'title', label: t('f.title'), value: it ? it.title : '' }, { k: 'url', label: t('f.url'), value: it ? it.url : 'https://' }]);
    if (!v) return;
    try {
      if (it) await req({ k: 'tileEdit', id: it.id, title: v.title, url: v.url });
      else await req({ k: 'tileAdd', title: v.title, url: v.url });
    } catch (e) { toast(errText(e)); }
    load();
  };
  // delete from the edit dialog is offered through the context menu
  grid.addEventListener('contextmenu', async (e) => {
    const tile = /** @type {HTMLElement} */ (e.target).closest('.tile');
    if (!tile) return;
    e.preventDefault();
    const idx = [...grid.children].indexOf(tile);
    /** @type {any[]} */ let items = [];
    try { items = await req({ k: 'tiles' }); } catch { return; }
    const it = items[idx];
    if (!it) return;
    menu(e.clientX, e.clientY, [{ label: t('f.edit'), icon: 'edit', on: () => editTile(it) },
      { label: t('f.delete'), icon: 'trash', on: async () => { try { await req({ k: 'tileDelete', id: it.id }); } catch (er) { toast(errText(er)); } load(); } }]);
  });
  load();
  return sec;
}

function ntpContinue() {
  const sec = h('section', { class: 'ntp-sec' }, h('h3', { text: t('ntp.continue') }));
  const others = tabs().filter((x) => !x.internal && x.id !== S.st.active).slice(-6).reverse();
  if (!others.length) return h('span');
  const list = h('div', { class: 'list' });
  for (const x of others) list.append(h('button', { class: 'item', onclick: () => post({ t: 'activate', id: x.id }) }, icon(x.life === 'sleeping' || x.life === 'discarded' ? 'moon' : 'globe'),
    h('span', { class: 'main' }, h('span', { text: tabTitle(x) }), h('span', { class: 'sub', text: hostOf(x.url) + ' · ' + t('life.' + x.life) }))));
  sec.append(list);
  return sec;
}

function ntpRecent() {
  const sec = h('section', { class: 'ntp-sec' }, h('h3', { text: t('ntp.recent') }));
  if (S.private) { sec.append(h('p', { class: 'note', text: t('hist.private') })); return sec; }
  const list = h('div', { class: 'list' });
  sec.append(list);
  req({ k: 'history', q: '', from: null, to: null, offset: 0 }).then((/** @type {any[]} */ v) => {
    for (const x of v.slice(0, 6)) list.append(h('button', { class: 'item', onclick: () => post({ t: 'go', input: x.url, newTab: false }) }, icon('globe'),
      h('span', { class: 'main' }, h('span', { text: x.title || x.url }), h('span', { class: 'sub', text: hostOf(x.url) }))));
  }).catch(() => {});
  return sec;
}

function ntpNotes() {
  const ta = /** @type {HTMLTextAreaElement} */ (h('textarea', { 'aria-label': t('ntp.notes'), maxlength: 20000 }));
  req({ k: 'note' }).then((v) => { ta.value = v || ''; }).catch(() => {});
  /** @type {any} */ let timer = 0;
  ta.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(() => req({ k: 'noteSet', text: ta.value }).catch((e) => toast(errText(e))), 600); });
  return h('section', { class: 'ntp-sec' }, h('h3', { text: t('ntp.notes') }), ta, h('p', { class: 'note', text: t('ntp.notesHint') }));
}

// ── history ──

/** @param {HTMLElement} el */
function pageHistory(el) {
  const p = h('div', { class: 'page' }, h('h1', { text: t('hist.title') }));
  el.append(p);
  if (S.private) { p.append(h('p', { class: 'note', text: t('hist.private') })); return; }
  if (!S.settings.history) p.append(h('p', { class: 'note', text: t('hist.off') }));
  const q = /** @type {HTMLInputElement} */ (h('input', { type: 'search', placeholder: t('hist.search'), 'aria-label': t('hist.search') }));
  const range = /** @type {HTMLSelectElement} */ (h('select', { 'aria-label': t('hist.range') },
    ...[['all', 'hist.r.all'], ['hour', 'hist.r.hour'], ['day', 'hist.r.day'], ['week', 'hist.r.week']].map(([v, k]) => h('option', { value: v, text: t(k) }))));
  const list = h('div', { class: 'list' });
  const more = h('button', { class: 'btn', text: t('hist.more') });
  let offset = 0;
  const from = () => ({ all: null, hour: Date.now() - 3600e3, day: Date.now() - 86400e3, week: Date.now() - 7 * 86400e3 })[/** @type {'all'} */ (range.value)];
  const load = async (/** @type {boolean} */ reset) => {
    if (reset) { offset = 0; list.replaceChildren(); }
    /** @type {any[]} */ let v = [];
    try { v = await req({ k: 'history', q: q.value, from: from(), to: null, offset }); } catch (e) { list.append(h('p', { class: 'err-text', text: errText(e) })); return; }
    offset += v.length;
    more.hidden = v.length < 100;
    if (reset && !v.length) list.append(h('p', { class: 'muted', text: t('hist.empty') }));
    let day = '';
    for (const x of v) {
      const d = new Date(x.at).toLocaleDateString(SB_LANG === 'tr' ? 'tr-TR' : 'en-US', { dateStyle: 'full' });
      if (d !== day) { day = d; list.append(h('h3', { text: d })); }
      const row = h('div', { class: 'item' }, icon('globe'),
        h('span', { class: 'main' }, h('button', { class: 'linkbtn', text: x.title || x.url, onclick: () => post({ t: 'go', input: x.url, newTab: false }) }),
          h('span', { class: 'sub', text: new Date(x.at).toLocaleTimeString(SB_LANG === 'tr' ? 'tr-TR' : 'en-US', { timeStyle: 'short' }) + ' · ' + x.url })),
        h('span', { class: 'acts' }, h('button', { class: 'icon', title: t('f.delete'), 'aria-label': t('f.delete'), onclick: async () => {
          try { await req({ k: 'historyDelete', id: x.id }); row.remove(); } catch (e) { toast(errText(e)); }
        } }, icon('trash'))));
      list.append(row);
    }
  };
  /** @type {any} */ let timer = 0;
  q.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(() => load(true), 200); });
  range.addEventListener('change', () => load(true));
  more.addEventListener('click', () => load(false));
  p.append(h('div', { class: 'row' }, q, range, h('span', { class: 'spacer' }), h('button', { class: 'btn danger', text: t('hist.clearRange'), onclick: async () => {
    if (!await confirmBox(t('hist.clearRange'), t('hist.clearKeeps'))) return;
    try { await req({ k: 'historyClear', from: from() || 0, to: Date.now() + 60000 }); } catch (e) { toast(errText(e)); }
    load(true);
  } })), h('p', { class: 'note', text: t('hist.redacted') }), list, more);
  load(true);
}

// ── bookmarks ──

/** @param {HTMLElement} el */
function pageBookmarks(el) {
  const p = h('div', { class: 'page' }, h('h1', { text: t('bmp.title') }));
  el.append(p);
  /** @type {Array<{id:number|null,title:string}>} */ const path = [{ id: null, title: t('bmp.root') }];
  const crumbs = h('div', { class: 'row' });
  const list = h('div', { class: 'list' });
  const q = /** @type {HTMLInputElement} */ (h('input', { type: 'search', placeholder: t('f.search'), 'aria-label': t('f.search') }));
  const cur = () => path[path.length - 1].id;
  const load = async () => {
    crumbs.replaceChildren(...path.map((c, i) => h('button', { class: 'linkbtn', text: (i ? '› ' : '') + c.title, onclick: () => { path.splice(i + 1); load(); } })));
    /** @type {any[]} */ let v = [];
    try { v = q.value.trim() ? await req({ k: 'bookmarkSearch', q: q.value }) : await req({ k: 'bookmarks', parent: cur() }); } catch (e) { list.replaceChildren(h('p', { class: 'err-text', text: errText(e) })); return; }
    list.replaceChildren();
    if (!v.length) list.append(h('p', { class: 'muted', text: t('hist.empty') }));
    v.forEach((b, i) => {
      const open = () => { if (b.folder) { path.push({ id: b.id, title: b.title }); q.value = ''; load(); } else post({ t: 'go', input: b.url, newTab: false }); };
      const sp = S.spaces.find((s) => s.id === b.space);
      list.append(h('div', { class: 'item' }, icon(b.folder ? 'folder' : 'star'),
        h('span', { class: 'main' }, h('button', { class: 'linkbtn', text: b.title || b.url, onclick: open }), b.folder ? null : h('span', { class: 'sub', text: b.url + (sp ? ' · ' + sp.name : '') })),
        h('span', { class: 'acts' },
          h('button', { class: 'icon', title: t('f.moveUp'), 'aria-label': t('f.moveUp'), disabled: i === 0 || !!q.value.trim(), onclick: async () => { await req({ k: 'bookmarkMove', id: b.id, parent: b.parent, pos: i - 1 }).catch((e) => toast(errText(e))); load(); loadBookmarks(); } }, icon('up')),
          h('button', { class: 'icon', title: t('f.moveDown'), 'aria-label': t('f.moveDown'), disabled: i === v.length - 1 || !!q.value.trim(), onclick: async () => { await req({ k: 'bookmarkMove', id: b.id, parent: b.parent, pos: i + 1 }).catch((e) => toast(errText(e))); load(); loadBookmarks(); } }, icon('chevd')),
          b.folder ? null : h('button', { class: 'icon' + (b.bar ? ' on' : ''), title: t('bmp.bar'), 'aria-label': t('bmp.bar'), 'aria-pressed': String(b.bar), onclick: async () => { await req({ k: 'bookmarkBar', id: b.id, on: !b.bar }).catch((e) => toast(errText(e))); load(); loadBookmarks(); } }, icon('pin')),
          b.folder ? null : h('button', { class: 'icon', title: t('tab.toSpace'), 'aria-label': t('tab.toSpace'), onclick: (/** @type {MouseEvent} */ e) => {
            menu(e.clientX, e.clientY, [{ label: t('f.none'), on: async () => { await req({ k: 'bookmarkSpace', id: b.id, space: null }).catch((er) => toast(errText(er))); load(); } },
              ...S.spaces.map((s) => ({ label: s.name, icon: 'folder', on: async () => { await req({ k: 'bookmarkSpace', id: b.id, space: s.id }).catch((er) => toast(errText(er))); load(); } }))]);
          } }, icon('folder')),
          h('button', { class: 'icon', title: t('f.edit'), 'aria-label': t('f.edit'), onclick: async () => {
            const fields = [{ k: 'title', label: t('f.title'), value: b.title }];
            if (!b.folder) fields.push({ k: 'url', label: t('f.url'), value: b.url });
            const r = await formBox(t('f.edit'), fields);
            if (!r) return;
            await req({ k: 'bookmarkEdit', id: b.id, title: r.title, url: b.folder ? null : r.url }).catch((e) => toast(errText(e)));
            load(); loadBookmarks();
          } }, icon('edit')),
          h('button', { class: 'icon', title: t('f.delete'), 'aria-label': t('f.delete'), onclick: async () => {
            if (b.folder && !await confirmBox(t('f.delete'), b.title)) return;
            await req({ k: 'bookmarkDelete', id: b.id }).catch((e) => toast(errText(e)));
            load(); loadBookmarks();
          } }, icon('trash')))));
    });
  };
  /** @type {any} */ let timer = 0;
  q.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(load, 200); });
  p.append(h('div', { class: 'row' }, q, h('span', { class: 'spacer' }),
    h('button', { class: 'btn', text: t('bmp.folder'), onclick: async () => {
      const r = await formBox(t('bmp.folder'), [{ k: 'title', label: t('f.name') }]);
      if (r) { await req({ k: 'bookmarkFolder', parent: cur(), title: r.title }).catch((e) => toast(errText(e))); load(); }
    } }),
    h('button', { class: 'btn', text: t('bmp.import'), onclick: async () => {
      try { const r = await req({ k: 'bookmarkImport' }); toast('bmp.imported', { n: r.added, s: r.skipped }); load(); loadBookmarks(); } catch (e) { if (e !== 'brw.err.cancelled') toast(errText(e)); }
    } }),
    h('button', { class: 'btn', text: t('bmp.export'), onclick: async () => {
      try { await req({ k: 'bookmarkExport' }); } catch (e) { if (e !== 'brw.err.cancelled') toast(errText(e)); }
    } })), h('p', { class: 'note', text: t('bmp.importNote') }), crumbs, list);
  load();
}

// ── downloads ──

/** @param {HTMLElement} el */
function pageDownloads(el) {
  const p = h('div', { class: 'page' }, h('h1', { text: t('dl.title') }));
  el.append(p);
  p.append(h('div', { class: 'row' }, h('span', { class: 'muted', text: t('dl.folder') + ': ' }), h('span', { text: S.downloadDir }),
    h('button', { class: 'btn sm', text: t('dl.change'), onclick: () => req({ k: 'downloadFolder' }).catch((e) => { if (e !== 'brw.err.cancelled') toast(errText(e)); }) }),
    h('span', { class: 'spacer' }),
    S.downloads.length ? h('button', { class: 'btn sm', text: t('dl.clear'), onclick: () => req({ k: 'downloadRemove', id: null }).then(() => req({ k: 'downloads' })).then((v) => { S.downloads = v; refreshPage(); }).catch((e) => toast(errText(e))) }) : null),
  h('p', { class: 'note', text: t('dl.noScan') }));
  const list = h('div', { class: 'list' });
  p.append(list);
  if (!S.downloads.length) list.append(h('p', { class: 'muted', text: t('dl.empty') }));
  for (const d of S.downloads) list.append(dlRow(d));
}

/** @type {Map<number,{at:number, rx:number}>} */
const dlSpeed = new Map();
/** @param {any} d */
function dlRow(d) {
  const acts = h('span', { class: 'row' });
  const act = (/** @type {string} */ a) => req({ k: 'downloadAct', id: d.id, act: a }).catch(async (e) => {
    if (e === 'brw.dl.confirm') {
      if (await confirmBox(d.file, t('dl.confirmOpen'), t('dl.open'))) req({ k: 'downloadAct', id: d.id, act: 'openConfirmed' }).catch((er) => toast(errText(er)));
    } else toast(errText(e));
  });
  if (d.live) {
    if (d.state === 'inProgress') acts.append(h('button', { class: 'btn sm', text: t('dl.pause'), onclick: () => act('pause') }));
    if (d.state === 'paused' || (d.state === 'interrupted' && d.canResume)) acts.append(h('button', { class: 'btn sm', text: t('dl.resume'), onclick: () => act('resume') }));
    acts.append(h('button', { class: 'btn sm', text: t('dl.cancel'), onclick: () => act('cancel') }));
  } else {
    if (d.state === 'completed' && d.exists !== false) {
      acts.append(h('button', { class: 'btn sm', text: t('dl.open'), onclick: () => act('open') }), h('button', { class: 'btn sm', text: t('dl.reveal'), onclick: () => act('reveal') }));
    }
    acts.append(h('button', { class: 'icon', title: t('dl.remove'), 'aria-label': t('dl.remove'), onclick: () => req({ k: 'downloadRemove', id: d.id }).then(() => req({ k: 'downloads' })).then((v) => { S.downloads = v; refreshPage(); }).catch((e) => toast(errText(e))) }, icon('x')));
  }
  let status = t('dl.' + d.state);
  if (d.state === 'completed' && d.exists === false) status = t('dl.missing');
  if (d.live && d.state === 'inProgress') {
    status = t('dl.of', { a: bytes(d.received), b: d.total !== null ? bytes(d.total) : t('f.unknown') });
    const prev = dlSpeed.get(d.id);
    const now = Date.now();
    if (prev && now > prev.at) {
      const sp = (d.received - prev.rx) / ((now - prev.at) / 1000);
      if (sp > 0) {
        status += ' · ' + t('dl.speed', { s: bytes(sp) });
        if (d.total !== null) status += ' · ' + t('dl.eta', { t: Math.ceil((d.total - d.received) / sp) + ' s' });
      }
    }
    dlSpeed.set(d.id, { at: now, rx: d.received });
  }
  const risk = d.risk === 'executable' ? 'dl.riskExecutable' : d.risk === 'macro' ? 'dl.riskMacro' : d.risk === 'archive' ? 'dl.riskArchive' : '';
  const prog = d.live ? h('div', { class: 'progress' + (d.total === null ? ' unknown' : '') }, h('i')) : null;
  if (prog && d.total) /** @type {HTMLElement} */ (prog.firstChild).style.width = Math.min(100, (d.received / d.total) * 100) + '%';
  return h('div', { class: 'item' }, icon(d.risk === 'executable' ? 'warn' : 'download'),
    h('span', { class: 'main' }, h('span', { text: d.file }), h('span', { class: 'sub', text: (d.origin || '') + ' · ' + status + ' · ' + when(d.started) }),
      risk ? h('span', { class: 'sub', text: t(risk) }) : null, prog), acts);
}

// ── settings ──

/** @param {HTMLElement} el */
function pageSettings(el) {
  const s = S.settings;
  const secs = [['general', 'set.general'], ['appearance', 'set.appearance'], ['startup', 'set.startup'], ['search', 'set.search'], ['tabs', 'set.tabs'], ['memory', 'set.memory'],
    ['spaces', 'set.spaces'], ['profiles', 'set.profiles'], ['privacy', 'set.privacy'], ['security', 'set.security'], ['downloads', 'set.downloads'], ['a11y', 'set.a11y'],
    ['keys', 'set.keys'], ['s', 'set.s'], ['ai', 'set.ai'], ['advanced', 'set.advanced'], ['about', 'set.about']];
  const nav = h('nav', { 'aria-label': t('set.title') });
  const body = h('div');
  for (const [id, k] of secs) nav.append(h('button', { text: t(k), onclick: () => body.querySelector('#s-' + id)?.scrollIntoView({ behavior: 'auto' }) }));
  /** @param {string} id @param {string} k @param {...any} kids */
  const sec = (id, k, ...kids) => h('section', { id: 's-' + id }, h('h2', { text: t(k) }), ...kids);
  /** @param {string} label @param {boolean} v @param {(v:boolean)=>void} on @param {string} [sub] */
  const check = (label, v, on, sub) => {
    const i = /** @type {HTMLInputElement} */ (h('input', { type: 'checkbox', checked: v }));
    i.addEventListener('change', () => on(i.checked));
    return h('label', { class: 'check' }, i, h('span', null, label, sub ? h('span', { class: 'sub', text: sub }) : null));
  };
  /** @param {string} label @param {string} v @param {Array<[string,string]>} opts @param {(v:string)=>void} on */
  const select = (label, v, opts, on) => {
    const e = /** @type {HTMLSelectElement} */ (h('select', null, ...opts.map(([val, txt]) => h('option', { value: val, text: txt }))));
    e.value = v;
    e.addEventListener('change', () => on(e.value));
    return h('label', { class: 'field' }, h('span', { text: label }), e);
  };
  /** @param {string} label @param {number} v @param {number} min @param {number} max @param {(v:number)=>void} on @param {boolean} [dis] */
  const num = (label, v, min, max, on, dis) => {
    const e = /** @type {HTMLInputElement} */ (h('input', { type: 'number', min, max, value: String(v), disabled: dis }));
    e.addEventListener('change', () => { const n = Math.round(Number(e.value)); if (Number.isFinite(n)) on(n); });
    return h('label', { class: 'field' }, h('span', { text: label }), e);
  };
  const sv = s.saver;
  /** @param {Record<string,any>} patch */
  const saver = (patch) => saveSettings({ saver: Object.assign({}, sv, patch) });
  const custom = sv.mode === 'custom';
  const neverIn = /** @type {HTMLInputElement} */ (h('input', { type: 'text', placeholder: t('mem.neverAdd'), 'aria-label': t('mem.never') }));
  const neverList = h('div', { class: 'chips' }, ...sv.never.map((/** @type {string} */ x) => h('button', { class: 'space-pill', title: t('f.delete'), onclick: () => saver({ never: sv.never.filter((/** @type {string} */ y) => y !== x) }) }, x, icon('x'))));
  neverIn.addEventListener('keydown', (e) => { if (e.key === 'Enter' && neverIn.value.trim()) saver({ never: [...sv.never, neverIn.value.trim()] }); });

  body.append(
    sec('general', 'set.general',
      select(t('set.lang'), s.lang, [['tr', t('lang.tr')], ['en', t('lang.en')]], (v) => saveSettings({ lang: v })),
      h('div', { class: 'field' }, h('span', { text: t('set.defaultBrowser') }), h('p', { class: 'note', text: t('set.defaultBrowserNote') }))),
    sec('appearance', 'set.appearance',
      select(t('set.theme'), s.theme, [['system', t('set.th.system')], ['light', t('set.th.light')], ['dark', t('set.th.dark')]], (v) => saveSettings({ theme: v })),
      h('h3', { text: t('set.ntp') }),
      ...['favorites', 'recent', 'continueBrowsing', 'spaces', 'notes', 'assistant', 'memory'].map((k) =>
        check(t('set.ntp.' + (k === 'continueBrowsing' ? 'continue' : k)), s.ntp[k], (v) => saveSettings({ ntp: Object.assign({}, s.ntp, { [k]: v }) })))),
    sec('startup', 'set.startup',
      select(t('set.startup'), s.startup, [['restore', t('set.st.restore')], ['newTab', t('set.st.newTab')]], (v) => saveSettings({ startup: v })),
      check(t('mem.lazy'), sv.lazyRestore, (v) => saver({ lazyRestore: v }))),
    sec('search', 'set.search',
      select(t('set.engine'), s.engine, S.engines.map((e) => /** @type {[string,string]} */ ([e, engineName(e)])), (v) => saveSettings({ engine: v })),
      h('p', { class: 'note', text: t('set.engineNote') })),
    sec('tabs', 'set.tabs',
      select(t('set.layout'), s.layout, [['horizontal', t('layout.horizontal')], ['vertical', t('layout.vertical')]], (v) => saveSettings({ layout: v }))),
    sec('memory', 'set.memory',
      select(t('mem.mode'), sv.mode, [['balanced', t('mem.m.balanced')], ['maxSavings', t('mem.m.maxSavings')], ['performance', t('mem.m.performance')], ['custom', t('mem.m.custom')]],
        (v) => saveSettings({ saver: Object.assign({}, sv, { mode: v }) })),
      sv.mode !== 'custom' ? h('p', { class: 'note', text: t('mem.m.' + sv.mode + 'Note') }) : null,
      h('fieldset', { disabled: !custom, class: 'card' },
        check(t('mem.sleep'), sv.sleep, (v) => saver({ sleep: v })),
        num(t('mem.sleepAfter'), sv.sleepAfterMin, 1, 1440, (v) => saver({ sleepAfterMin: v })),
        check(t('mem.discard'), sv.discard, (v) => saver({ discard: v })),
        num(t('mem.discardAfter'), sv.discardAfterMin, 5, 10080, (v) => saver({ discardAfterMin: v })),
        num(t('mem.maxLive'), sv.maxLive, 0, 100, (v) => saver({ maxLive: v })),
        check(t('mem.protectMedia'), sv.protectMedia, (v) => saver({ protectMedia: v })),
        check(t('mem.protectDownloads'), sv.protectDownloads, (v) => saver({ protectDownloads: v })),
        check(t('mem.background'), sv.background === 'reduced', (v) => saver({ background: v ? 'reduced' : 'normal' }))),
      h('h3', { text: t('mem.never') }), neverIn, neverList,
      h('p', { class: 'note', text: t('mem.never.always') }), h('p', { class: 'note', text: t('mem.how') })),
    sec('spaces', 'set.spaces', h('p', { class: 'note', text: t('spaces.isoNote') }), h('button', { class: 'btn', text: t('spaces.title'), onclick: () => openPage('spaces') })),
    sec('profiles', 'set.profiles', profilesBlock()),
    sec('privacy', 'set.privacy',
      check(t('set.history'), s.history, (v) => saveSettings({ history: v })),
      num(t('set.historyDays'), s.historyDays, 1, 3650, (v) => saveSettings({ historyDays: v })),
      select(t('priv.tracking'), s.tracking, [['none', t('priv.t.none')], ['basic', t('priv.t.basic')], ['balanced', t('priv.t.balanced')], ['strict', t('priv.t.strict')]], (v) => saveSettings({ tracking: v })),
      h('p', { class: 'note', text: t('priv.trackingNote') }),
      h('button', { class: 'btn', text: t('priv.title'), onclick: () => openPage('privacy') }), ' ',
      h('button', { class: 'btn', text: t('perm.title'), onclick: () => openPage('permissions') })),
    sec('security', 'set.security',
      check(t('priv.smartScreen'), s.smartScreen, (v) => saveSettings({ smartScreen: v }), t('priv.smartScreenNote')),
      h('p', { class: 'note', text: t('priv.cert') }), h('p', { class: 'note', text: t('priv.passwords') }), h('p', { class: 'note', text: t('priv.extensions') }), h('p', { class: 'note', text: t('priv.adblock') })),
    sec('downloads', 'set.downloads',
      h('div', { class: 'row' }, h('span', { text: S.downloadDir }), h('button', { class: 'btn sm', text: t('dl.change'), onclick: () => req({ k: 'downloadFolder' }).catch((e) => { if (e !== 'brw.err.cancelled') toast(errText(e)); }) })),
      check(t('set.askFolder'), s.askDownloadFolder, (v) => saveSettings({ askDownloadFolder: v })),
      h('p', { class: 'note', text: t('dl.noScan') })),
    sec('a11y', 'set.a11y', check(t('set.reducedMotion'), s.reducedMotion, (v) => saveSettings({ reducedMotion: v }))),
    sec('keys', 'set.keys', h('p', { class: 'note', text: t('shortcut.list') })),
    sec('s', 'set.s',
      check(t('set.sLink'), s.sLink, (v) => saveSettings({ sLink: v }), t('set.sLinkNote')),
      check(t('set.island'), s.islandDownloads, (v) => saveSettings({ islandDownloads: v })),
      h('p', { class: 'note', text: S.st.link ? t('link.ok') + ' · S ' + S.st.link.version : t('link.off') })),
    sec('ai', 'set.ai', check(t('set.aiPanel'), s.aiPanel, (v) => saveSettings({ aiPanel: v })), h('p', { class: 'note', text: t('ai.prepNote') }), h('p', { class: 'note', text: t('ai.injection') })),
    sec('advanced', 'set.advanced',
      check(t('set.gpu'), s.gpu, (v) => saveSettings({ gpu: v }), t('set.gpuNote')),
      check(t('set.devtools'), s.devtools, (v) => saveSettings({ devtools: v }), t('set.devtoolsNote'))),
    sec('about', 'set.about', aboutBlock()),
  );
  el.append(h('div', { class: 'page' }, h('h1', { text: t('set.title') }), h('div', { class: 'settings' }, nav, body)));
}

function profilesBlock() {
  const wrap = h('div');
  wrap.append(h('p', { class: 'note', text: t('prof.note') }));
  const list = h('div', { class: 'list' });
  const all = [{ name: 'default', label: SB_LANG === 'tr' ? 'Varsayılan' : 'Default', color: 'orange' }, ...S.profiles];
  for (const p of all) {
    const current = p.name === S.profile;
    list.append(h('div', { class: 'item c-' + p.color }, h('span', { class: 'dot' }), h('span', { class: 'main' }, h('span', { text: p.label }), current ? h('span', { class: 'sub', text: t('prof.current') }) : null),
      current ? null : h('button', { class: 'btn sm', text: t('prof.open'), onclick: () => post({ t: 'window', private: false, profile: p.name }) }),
      current || p.name === 'default' ? null : h('button', { class: 'btn sm danger', text: t('prof.delete'), onclick: async () => {
        if (!await confirmBox(t('prof.delete'), t('prof.deleteConfirm', { name: p.label }), t('prof.delete'))) return;
        try { await req({ k: 'profileDelete', name: p.name }); toast('prof.delete'); } catch (e) { toast(errText(e)); }
      } })));
  }
  wrap.append(list, h('button', { class: 'btn', text: t('prof.new'), disabled: S.private, onclick: async () => {
    const v = await formBox(t('prof.new'), [{ k: 'label', label: t('f.name') }], { color: 'blue' });
    if (v) { try { await req({ k: 'profileAdd', label: v.label, color: v.color || 'blue' }); } catch (e) { toast(errText(e)); } }
  } }));
  return wrap;
}

function aboutBlock() {
  return h('dl', { class: 'kv' },
    h('dt', { text: t('set.version') }), h('dd', { text: S.version }),
    h('dt', { text: t('set.runtime') }), h('dd', { text: S.runtime || t('f.unknown') }),
    h('dt', { text: t('menu.profiles') }), h('dd', { text: S.private ? t('app.private') : S.profile }));
}

/** @param {HTMLElement} el */
function pageAbout(el) {
  el.append(h('div', { class: 'page' }, h('div', { class: 'row' }, h('img', { src: '/logo.svg', alt: '', width: '40', height: '40' }), h('h1', { text: 'S Browser' })),
    h('p', { text: t('about.body') }), aboutBlock(), S.st.newRuntime ? h('p', { class: 'note', text: t('set.newRuntime') }) : null,
    h('h2', { text: t('set.keys') }), h('p', { class: 'note', text: t('shortcut.list') })));
}

// ── permissions ──

/** @param {HTMLElement} el */
function pagePerms(el) {
  const p = h('div', { class: 'page' }, h('h1', { text: t('perm.title') }));
  el.append(p);
  const list = h('div');
  p.append(h('p', { class: 'note', text: t('perm.voiceNote') }), h('div', { class: 'row' }, h('span', { class: 'spacer' }),
    h('button', { class: 'btn danger', text: t('perm.resetAll'), onclick: async () => { await req({ k: 'permClear', origin: null }).catch((e) => toast(errText(e))); load(); } })), list);
  const load = async () => {
    /** @type {any[]} */ let v = [];
    try { v = await req({ k: 'perms' }); } catch (e) { list.replaceChildren(h('p', { class: 'err-text', text: errText(e) })); return; }
    list.replaceChildren();
    if (!v.length) list.append(h('p', { class: 'muted', text: t('perm.empty') }));
    /** @type {Map<string, any[]>} */ const by = new Map();
    for (const x of v) { if (!by.has(x.origin)) by.set(x.origin, []); by.get(x.origin)?.push(x); }
    for (const [origin, rows] of by) {
      const card = h('div', { class: 'card' }, h('div', { class: 'row' }, h('strong', { text: origin }), h('span', { class: 'spacer' }),
        h('button', { class: 'btn sm', text: t('perm.reset'), onclick: async () => { await req({ k: 'permClear', origin }).catch((e) => toast(errText(e))); load(); } })));
      for (const r of rows) {
        const sel = /** @type {HTMLSelectElement} */ (h('select', { 'aria-label': t('perm.k.' + r.kind) },
          h('option', { value: 'allow', text: t('perm.d.allow') }), h('option', { value: 'block', text: t('perm.d.block') }), h('option', { value: '', text: t('perm.default') })));
        sel.value = r.decision;
        sel.addEventListener('change', async () => { await req({ k: 'permSet', origin, kind: r.kind, decision: sel.value || null }).catch((e) => toast(errText(e))); load(); });
        card.append(h('div', { class: 'item' }, h('span', { class: 'main', text: t('perm.k.' + r.kind) }), sel));
      }
      list.append(card, h('div', { class: 'spacer' }));
    }
  };
  load();
}

// ── privacy ──

/** @param {HTMLElement} el */
function pagePrivacy(el) {
  const p = h('div', { class: 'page' }, h('h1', { text: t('priv.title') }));
  el.append(p);
  /** @type {Record<string, HTMLInputElement>} */ const ks = {};
  const kinds = ['history', 'cookies', 'cache', 'storage', 'downloads', 'permissions'];
  const box = h('div', { class: 'card' });
  for (const k of kinds) {
    ks[k] = /** @type {HTMLInputElement} */ (h('input', { type: 'checkbox', checked: k === 'history' || k === 'cache' }));
    box.append(h('label', { class: 'check' }, ks[k], h('span', { text: t('priv.k.' + k) })));
  }
  const range = /** @type {HTMLSelectElement} */ (h('select', { 'aria-label': t('priv.range') }, ...[['all', 'hist.r.all'], ['hour', 'hist.r.hour'], ['day', 'hist.r.day'], ['week', 'hist.r.week']].map(([v, k]) => h('option', { value: v, text: t(k) }))));
  box.append(h('div', { class: 'row' }, range, h('span', { class: 'spacer' }), h('button', { class: 'btn primary', text: t('priv.clear'), onclick: async () => {
    const sel = kinds.filter((k) => ks[k].checked);
    if (!sel.length) return;
    if (!await confirmBox(t('priv.clear'), sel.map((k) => t('priv.k.' + k)).join(', '))) return;
    const since = /** @type {any} */ ({ all: null, hour: Date.now() - 3600e3, day: Date.now() - 86400e3, week: Date.now() - 7 * 86400e3 })[range.value];
    try { await req({ k: 'clearData', kinds: sel, sinceMs: since }); toast('priv.cleared'); } catch (e) { toast(errText(e)); }
  } })));
  const s = S.settings;
  const trk = /** @type {HTMLSelectElement} */ (h('select', { 'aria-label': t('priv.tracking') }, ...['none', 'basic', 'balanced', 'strict'].map((v) => h('option', { value: v, text: t('priv.t.' + v) }))));
  trk.value = s.tracking;
  trk.addEventListener('change', () => saveSettings({ tracking: trk.value }));
  const ss = /** @type {HTMLInputElement} */ (h('input', { type: 'checkbox', checked: s.smartScreen }));
  ss.addEventListener('change', () => saveSettings({ smartScreen: ss.checked }));
  p.append(h('h2', { text: t('priv.clear') }), box,
    h('h2', { text: t('priv.tracking') }), trk, h('p', { class: 'note', text: t('priv.trackingNote') }),
    h('h2', { text: t('set.security') }), h('label', { class: 'check' }, ss, h('span', null, t('priv.smartScreen'), h('span', { class: 'sub', text: t('priv.smartScreenNote') }))),
    ...['priv.popups', 'priv.cert', 'priv.passwords', 'priv.extensions', 'priv.adblock', 'priv.private'].map((k) => h('p', { class: 'note', text: t(k) })),
    h('button', { class: 'btn', text: t('perm.title'), onclick: () => openPage('permissions') }));
}

// ── task manager ──

/** @param {HTMLElement} el */
function pageTasks(el) {
  el.append(h('div', { class: 'page' }, h('h1', { text: t('tasks.title') }), h('p', { class: 'note', text: t('tasks.note') }), h('div', { class: 'tasks-body' }, h('p', { class: 'muted', text: '…' }))));
}

/** @param {any} d */
function renderTasks(d) {
  for (let i = 0; i < 2; i++) {
    if (paneState[i].page !== 'tasks') continue;
    const body = $('#pane' + i).querySelector('.tasks-body');
    if (!body) continue;
    const name = (/** @type {number} */ id) => { const x = tabById(id); return x ? tabTitle(x) : '#' + id; };
    const rows = d.rows.map((/** @type {any} */ r) => {
      let owner = '';
      if (r.owner.kind === 'tab') owner = r.owner.tabs.map(name).join(', ');
      else if (r.owner.kind === 'shared') owner = t('tasks.shared') + ': ' + r.owner.tabs.map(name).join(', ');
      else if (r.owner.kind === 'browser') owner = t('tasks.browserWide');
      else owner = t('tasks.unknown');
      const tabIds = r.owner.kind === 'tab' ? r.owner.tabs : [];
      return h('tr', null, h('td', { text: t('tasks.k.' + r.kind) }), h('td', { class: 'num', text: String(r.pid) }),
        h('td', { class: 'num', text: bytes(r.privateBytes) }), h('td', { class: 'num', text: bytes(r.workingSet) }),
        h('td', { class: 'num', text: r.cpu === null || r.cpu === undefined ? '—' : r.cpu.toFixed(1) + '%' }), h('td', { text: owner }),
        h('td', null, tabIds.length === 1 ? h('span', { class: 'row' },
          h('button', { class: 'btn sm', text: t('tab.sleep'), onclick: () => post({ t: 'sleep', id: tabIds[0] }) }),
          h('button', { class: 'btn sm', text: t('tasks.endTab'), onclick: () => post({ t: 'close', id: tabIds[0] }) })) : null));
    });
    body.replaceChildren(h('p', { text: t('tasks.total', { v: bytes(d.totalPrivate) }) }),
      h('table', { class: 't' }, h('thead', null, h('tr', null, ...['tasks.process', 'tasks.pid', 'tasks.private', 'tasks.ws', 'tasks.cpu', 'tasks.owner', ''].map((k) => h('th', { text: k ? t(k) : '' })))), h('tbody', null, ...rows)),
      h('h3', { text: t('tasks.owner') }),
      h('div', { class: 'list' }, ...d.tabs.map((/** @type {any} */ x) => h('div', { class: 'item' }, h('span', { class: 'main', text: (x.title || '#' + x.id) }), h('span', { class: 'sub', text: t('life.' + x.life) })))));
  }
}

// ── Project Spaces ──

/** @param {HTMLElement} el */
function pageSpaces(el) {
  const p = h('div', { class: 'page' }, h('h1', { text: t('spaces.title') }), h('p', { class: 'note', text: t('spaces.isoNote') }));
  el.append(p);
  const list = h('div');
  p.append(h('div', { class: 'row' }, h('span', { class: 'spacer' }), h('button', { class: 'btn primary', text: t('spaces.new'), onclick: async () => {
    const v = await formBox(t('spaces.new'), [{ k: 'name', label: t('f.name') }], { color: 'orange' });
    if (v) { try { await req({ k: 'spaceAdd', name: v.name, color: v.color || 'orange', icon: 'folder' }); } catch (e) { toast(errText(e)); } await loadSpaces(); load(); }
  } })), list);
  const devBox = h('div');
  p.append(h('h2', { text: t('spaces.devLinks') }), devBox);
  req({ k: 'sDevLinks' }).then((r) => {
    const links = r.items || [];
    if (!links.length) { devBox.append(h('p', { class: 'muted', text: t('hist.empty') })); return; }
    for (const l of links) devBox.append(h('div', { class: 'item' }, icon('code'), h('span', { class: 'main' }, h('span', { text: 'http://localhost:' + l.port }), l.project ? h('span', { class: 'sub', text: l.project }) : null),
      h('button', { class: 'btn sm', text: t('f.open'), onclick: () => post({ t: 'newTab', url: 'http://localhost:' + l.port + '/' }) })));
  }).catch((e) => devBox.append(h('p', { class: 'muted', text: errText(e) })));

  const load = async () => {
    list.replaceChildren();
    if (!S.spaces.length) { list.append(h('p', { class: 'muted', text: t('spaces.empty') })); return; }
    for (const s of S.spaces) {
      const links = h('div', { class: 'list' });
      const card = h('div', { class: 'card c-' + s.color },
        h('div', { class: 'row' }, h('span', { class: 'dot' }), h('strong', { text: s.name }), h('span', { class: 'spacer' }),
          h('button', { class: 'btn sm', text: t('f.open'), onclick: () => post({ t: 'space', id: s.id }) }),
          s.profile ? h('button', { class: 'btn sm', text: t('spaces.openWindow'), onclick: () => post({ t: 'window', private: false, profile: s.profile }) }) : null,
          h('button', { class: 'icon', title: t('f.edit'), 'aria-label': t('f.edit'), onclick: async () => {
            const v = await formBox(t('f.edit'), [{ k: 'name', label: t('f.name'), value: s.name }], { color: s.color });
            if (v) { await req({ k: 'spaceEdit', id: s.id, name: v.name, color: v.color || s.color, icon: s.icon }).catch((e) => toast(errText(e))); await loadSpaces(); load(); }
          } }, icon('edit')),
          h('button', { class: 'icon', title: t('f.delete'), 'aria-label': t('f.delete'), onclick: async () => {
            if (!await confirmBox(t('f.delete'), s.name)) return;
            await req({ k: 'spaceDelete', id: s.id }).catch((e) => toast(errText(e))); await loadSpaces(); load();
          } }, icon('trash'))),
        h('div', { class: 'kv' },
          h('dt', { text: t('spaces.project') }), h('dd', null, s.projectName ? h('span', { text: s.projectName + ' ' }) : h('span', { class: 'muted', text: t('f.none') + ' ' }),
            h('button', { class: 'btn sm', text: t(s.projectId ? 'spaces.unlinkProject' : 'spaces.linkProject'), onclick: async (/** @type {MouseEvent} */ e) => {
              if (s.projectId) { await req({ k: 'spaceProject', id: s.id, projectId: null, projectName: null }).catch((er) => toast(errText(er))); await loadSpaces(); load(); return; }
              const at = { x: e.clientX, y: e.clientY };
              try {
                const r = await req({ k: 'sProjects' });
                const ps = r.items || [];
                if (!ps.length) { toast('spaces.noProjects'); return; }
                menu(at.x, at.y, ps.slice(0, 50).map((/** @type {any} */ pr) => ({ label: pr.name, icon: 'folder', on: async () => {
                  await req({ k: 'spaceProject', id: s.id, projectId: pr.id, projectName: pr.name }).catch((er) => toast(errText(er))); await loadSpaces(); load();
                } })));
              } catch (er) { toast(errText(er) || t('spaces.noS')); }
            } })),
          h('dt', { text: t('spaces.profile') }), h('dd', null, profileSelect(s))),
        h('h3', { text: t('spaces.links') }), links,
        h('div', { class: 'row' },
          h('button', { class: 'btn sm', text: t('spaces.addCurrent'), disabled: !activeTab() || !!activeTab()?.internal, onclick: async () => {
            const a = activeTab(); if (!a) return;
            await req({ k: 'linkAdd', space: s.id, title: a.title || hostOf(a.url), url: a.url }).catch((e) => toast(errText(e))); loadLinks();
          } }),
          h('button', { class: 'btn sm', text: t('spaces.addLink'), onclick: async () => {
            const v = await formBox(t('spaces.addLink'), [{ k: 'title', label: t('f.title') }, { k: 'url', label: t('f.url'), value: 'https://' }]);
            if (v) { await req({ k: 'linkAdd', space: s.id, title: v.title, url: v.url }).catch((e) => toast(errText(e))); loadLinks(); }
          } })));
      const loadLinks = async () => {
        /** @type {any[]} */ let v = [];
        try { v = await req({ k: 'spaceLinks', id: s.id }); } catch { /* empty */ }
        links.replaceChildren(...v.map((l) => h('div', { class: 'item' }, icon('globe'), h('span', { class: 'main' }, h('button', { class: 'linkbtn', text: l.title || l.url, onclick: () => post({ t: 'newTab', url: l.url }) }), h('span', { class: 'sub', text: l.url })),
          h('span', { class: 'acts' }, h('button', { class: 'icon', 'aria-label': t('f.delete'), title: t('f.delete'), onclick: async () => { await req({ k: 'linkDelete', id: l.id }).catch((e) => toast(errText(e))); loadLinks(); } }, icon('trash'))))));
      };
      loadLinks();
      list.append(card, h('div', { class: 'spacer' }));
    }
  };
  /** @param {any} s */
  const profileSelect = (s) => {
    const sel = /** @type {HTMLSelectElement} */ (h('select', { 'aria-label': t('spaces.profile') }, h('option', { value: '', text: t('spaces.profileNone') }),
      ...S.profiles.map((pr) => h('option', { value: pr.name, text: pr.label }))));
    sel.value = s.profile || '';
    sel.addEventListener('change', async () => { await req({ k: 'spaceProfile', id: s.id, profile: sel.value || null }).catch((e) => toast(errText(e))); await loadSpaces(); load(); });
    return sel;
  };
  load();
}

// ── S Assistant panel (opened only by the user; nothing is read or sent before the user confirms) ──

/** @param {string} [task] @param {string} [target] */
function openAi(task, target) {
  if (!S.settings.aiPanel) return;
  const ai = $('#ai');
  ai.hidden = false;
  renderToolbar();
  buildAi(task || 'summarize', target);
  sendLayout(true);
}
function closeAi() {
  const ai = $('#ai');
  ai.hidden = true;
  ai.replaceChildren();
  if (aiToken) { req({ k: 'askDrop', token: aiToken }).catch(() => {}); aiToken = ''; }
  renderToolbar();
  sendLayout(true);
}

let aiToken = '';
/** @param {string} task @param {string} [target] */
function buildAi(task, target) {
  const ai = $('#ai');
  ai.replaceChildren();
  const body = h('div', { class: 'body' });
  ai.append(h('div', { class: 'head' }, icon('spark'), h('span', { text: t('ai.title') }), h('span', { class: 'spacer' }),
    h('button', { class: 'icon', 'aria-label': t('f.close'), title: t('f.close'), onclick: closeAi }, icon('x'))), body);
  const link = S.st.link;
  if (!link) {
    body.append(h('p', { class: 'note', text: t('ai.off') }));
    req({ k: 'sStatus' }).then(() => setTimeout(() => { if (S.st.link && !$('#ai').hidden) buildAi(task, target); }, 400)).catch(() => {});
    return;
  }
  const taskSel = /** @type {HTMLSelectElement} */ (h('select', { 'aria-label': t('ai.task') }, ...['summarize', 'ask', 'explain', 'translate', 'keyPoints', 'research'].map((k) => h('option', { value: k, text: t('ai.t.' + k) }))));
  taskSel.value = task;
  const q = /** @type {HTMLTextAreaElement} */ (h('textarea', { 'aria-label': t('ai.question'), maxlength: 4000 }));
  const qField = h('label', { class: 'field' }, h('span', { text: t('ai.question') }), q);
  const src = /** @type {HTMLSelectElement} */ (h('select', { 'aria-label': t('ai.share') }, h('option', { value: 'selection', text: t('ai.s.selection') }), h('option', { value: 'page', text: t('ai.s.page') }), h('option', { value: 'none', text: t('ai.s.none') })));
  const lang = /** @type {HTMLSelectElement} */ (h('select', { 'aria-label': t('ai.target') }, ...['tr', 'en', 'de', 'fr', 'es', 'it', 'ar', 'ru', 'ja', 'zh'].map((l) => h('option', { value: l, text: l }))));
  lang.value = target || (SB_LANG === 'tr' ? 'tr' : 'en');
  const langField = h('label', { class: 'field' }, h('span', { text: t('ai.target') }), lang);
  const url = /** @type {HTMLInputElement} */ (h('input', { type: 'checkbox' }));
  const out = h('div');
  const sync = () => {
    const tk = taskSel.value;
    qField.hidden = !(tk === 'ask' || tk === 'research');
    langField.hidden = tk !== 'translate';
    src.value = tk === 'explain' || tk === 'translate' ? 'selection' : (src.value === 'selection' && tk === 'summarize' ? 'page' : src.value);
  };
  taskSel.addEventListener('change', sync);
  sync();
  if (!link.assistant) body.append(h('p', { class: 'note', text: t('ai.noAssistant') }));
  body.append(h('label', { class: 'field' }, h('span', { text: t('ai.task') }), taskSel), qField, langField,
    h('label', { class: 'field' }, h('span', { text: t('ai.share') }), src),
    h('label', { class: 'check' }, url, h('span', { text: t('ai.includeUrl') })),
    h('p', { class: 'note', text: t('ai.prepNote') }), h('p', { class: 'note', text: t('ai.injection') }),
    h('button', { class: 'btn primary', text: t('ai.prepare'), disabled: !link.assistant, onclick: () => prepare() }), out,
    h('h3', { text: 'S' }),
    h('button', { class: 'btn', text: t('ai.saveNote'), disabled: !link.knowledge, onclick: () => saveNote() }), ' ',
    h('button', { class: 'btn', text: t('ai.vision'), disabled: !link.vision, onclick: () => sendVision() }),
    h('h3', { text: t('res.title') }),
    h('p', { class: 'note', text: S.private ? t('res.private') : t('res.note') }),
    h('button', { class: 'btn', text: t('res.page'), disabled: !link.research || S.private, onclick: () => research(false) }), ' ',
    h('button', { class: 'btn', text: t('res.related'), disabled: !link.research || S.private, onclick: () => research(true) }));

  const prepare = async () => {
    out.replaceChildren(h('p', { class: 'muted', text: t('ai.read') }));
    if (aiToken) { req({ k: 'askDrop', token: aiToken }).catch(() => {}); aiToken = ''; }
    let content = '';
    if (src.value !== 'none') {
      try { content = (await req({ k: 'pageText', selection: src.value === 'selection' })).text || ''; } catch (e) { out.replaceChildren(h('p', { class: 'err-text', text: errText(e) })); return; }
      if (!content.trim()) { out.replaceChildren(h('p', { class: 'err-text', text: t('ai.empty') })); return; }
    }
    const a = activeTab();
    let plan;
    try {
      plan = await req({ k: 'askPlan', task: taskSel.value, question: q.value, content, url: url.checked && a && !a.internal ? a.url : null, target: taskSel.value === 'translate' ? lang.value : null });
    } catch (e) { out.replaceChildren(h('p', { class: 'err-text', text: errText(e) })); return; }
    aiToken = plan.token;
    const maxTok = plan.max_answer_tokens ?? plan.maxAnswerTokens;
    // null entries are left out (replaceChildren would print them as the text "null")
    out.replaceChildren(...[h('h3', { text: t('ai.plan') }),
      h('dl', { class: 'kv' }, h('dt', { text: t('ai.provider') }), h('dd', { text: plan.provider }), h('dt', { text: t('ai.model') }), h('dd', { text: plan.model }),
        h('dt', { text: t('ai.host') }), h('dd', { text: plan.host })),
      plan.external ? h('p', null, h('span', { class: 'pill-warn', text: t('ai.external') })) : h('p', { class: 'note', text: t('ai.local') }),
      plan.paid ? h('p', null, h('span', { class: 'pill-warn', text: t('ai.paid') })) : null,
      h('p', { class: 'note', text: t('ai.maxTokens', { n: maxTok }) + ' · ' + t('ai.chars', { n: plan.payload.length }) }),
      h('div', { class: 'payload', text: plan.payload }),
      h('div', { class: 'row' }, h('button', { class: 'btn', text: t('ai.drop'), onclick: () => { req({ k: 'askDrop', token: plan.token }).catch(() => {}); aiToken = ''; out.replaceChildren(); } }),
        h('button', { class: 'btn primary', text: t('ai.send'), onclick: () => run(plan) }))].filter((x) => x !== null));
  };
  /** @param {any} plan */
  const run = async (plan) => {
    out.replaceChildren(h('p', { class: 'muted', text: t('ai.wait') }));
    try {
      const r = await req({ k: 'askRun', token: plan.token, digest: plan.digest });
      aiToken = '';
      // the answer is plain text, shown as text
      out.replaceChildren(...[h('h3', { text: t('ai.answer') }), h('div', { class: 'answer', text: r.text }), r.truncated ? h('p', { class: 'note', text: t('ai.truncated') }) : null].filter((x) => x !== null));
    } catch (e) { aiToken = ''; out.replaceChildren(h('p', { class: 'err-text', text: errText(e) })); }
  };
  const saveNote = async () => {
    const a = activeTab();
    if (!a || a.internal) { toast('brw.ai.noPage'); return; }
    let text = '';
    try { text = (await req({ k: 'pageText', selection: true })).text || ''; } catch (e) { toast(errText(e)); return; }
    if (!text.trim()) { toast('ai.empty'); return; }
    const v = await formBox(t('ai.saveNote'), [{ k: 'title', label: t('f.title'), value: (a.title || hostOf(a.url)).slice(0, 200) }]);
    if (!v) return;
    try { await req({ k: 'saveNote', title: v.title, url: a.url, text }); toast('ai.saved'); } catch (e) { toast(errText(e)); }
  };
  /** Phase 25: the chosen text becomes a research draft in S; nothing is searched until the user approves the plan there. */
  const research = async (/** @type {boolean} */ related) => {
    const a = activeTab();
    if (!a || a.internal) { toast('brw.ai.noPage'); return; }
    let text = '';
    try { text = (await req({ k: 'pageText', selection: src.value === 'selection' })).text || ''; } catch (e) { toast(errText(e)); return; }
    if (!text.trim()) { toast('ai.empty'); return; }
    if (!await confirmBox(t(related ? 'res.related' : 'res.page'), t('res.confirm', { n: text.length }))) return;
    try { await req({ k: 'research', title: (a.title || hostOf(a.url)).slice(0, 200), url: a.url, text, related }); toast('res.sent'); } catch (e) { toast(errText(e)); }
  };
  const sendVision = async () => {
    if (!await confirmBox(t('ai.vision'), t('ai.visionNote'))) return;
    try { await req({ k: 'vision' }); toast('ai.visionSent'); } catch (e) { toast(errText(e)); }
  };
}

// ── keyboard inside the interface (page shortcuts are delivered by the host) ──

document.addEventListener('keydown', (e) => {
  if (e.key === 'F6') { e.preventDefault(); startEdit(); }
});

// ── start ──
document.querySelectorAll('[data-icon]').forEach((b) => { if (!b.firstChild) b.append(icon(/** @type {HTMLElement} */ (b).dataset.icon || 'globe')); });
post({ t: 'ready' });
sendLayout(true);
