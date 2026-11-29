// Shared focus timer (real countdown; ticks once per second only while running and visible).
type L = () => void;
const TOTAL = 25 * 60;
let left = TOTAL; let running = false; let timer = 0;
const ls = new Set<L>();
const emit = () => ls.forEach((l) => l());
function tick() { if (document.hidden) return; left = Math.max(0, left - 1); if (!left) pause(); emit(); }
export function start() { if (running || !left) return; running = true; timer = window.setInterval(tick, 1000); emit(); }
export function pause() { running = false; clearInterval(timer); emit(); }
export function reset() { pause(); left = TOTAL; emit(); }
export const focusState = () => ({ left, running, total: TOTAL, progress: 1 - left / TOTAL });
export const fmt = (s = left) => `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
export const onFocus = (l: L) => { ls.add(l); return () => ls.delete(l); };
