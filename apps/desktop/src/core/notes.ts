// Phase 27 — S Note Studio status shared by the Studio, Home and S Command. Read when a surface asks and again when Rust
// reports a change (the event carries no data). Nothing polls.
import { listen } from "@tauri-apps/api/event";
import { commands, type NtStatus_Serialize as NtStatus } from "../ipc/bindings";

let st: NtStatus | null = null; let started = false; let seq = 0; let timer = 0;
const subs = new Set<(s: NtStatus | null) => void>();
const changed = new Set<() => void>();
export const notesState = () => st;
export async function refreshNotes() {
  const my = ++seq;
  const s = await commands.notesGetStatus().catch(() => null); // refused while the module is off
  if (my !== seq) return;
  st = s; subs.forEach((f) => f(st));
}
function start() {
  if (started) return;
  started = true;
  void listen("notes://changed", () => {
    changed.forEach((f) => f());
    if (subs.size && !timer) timer = window.setTimeout(() => { timer = 0; void refreshNotes(); }, 150);
  }).catch(() => {});
}
export function onNotes(f: (s: NtStatus | null) => void) { subs.add(f); start(); if (st) f(st); void refreshNotes(); return () => { subs.delete(f); }; }
export function onNotesChanged(f: () => void) { changed.add(f); start(); return () => { changed.delete(f); }; }

/** The local day (`YYYY-MM-DD`) in the user's time zone, never UTC. */
export function localDay(d = new Date()) {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}
/** Template values, formatted in the user's language. */
export function vars(title = "", project = "") {
  const loc = document.documentElement.lang === "en" ? "en-GB" : "tr-TR"; const d = new Date();
  return { date: d.toLocaleDateString(loc, { day: "numeric", month: "long", year: "numeric" }), time: d.toLocaleTimeString(loc, { hour: "2-digit", minute: "2-digit" }), title, project };
}
/** Opens today's note (made from the daily template the first time). Returns its id. */
export const openToday = () => commands.notesOpenDaily(localDay(), vars());

/** Words and characters of a text, counted from the text itself. Reading time: 200 words a minute. */
export function counts(text: string) {
  const words = text.match(/[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*/gu)?.length ?? 0;
  return { words, chars: [...text].length, minutes: Math.max(words ? 1 : 0, Math.round(words / 200)) };
}
