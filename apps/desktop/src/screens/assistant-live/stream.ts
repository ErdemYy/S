// Streaming text outside React state: deltas go to a tiny per-conversation buffer and only the one subscribed
// <StreamText> re-renders (the message list does not re-render per token).
type Fn = (text: string) => void;
const buf = new Map<string, { turn: string; text: string }>();
const subs = new Map<string, Set<Fn>>();

export function pushDelta(conv: string, turn: string, text: string) {
  const cur = buf.get(conv);
  const next = cur && cur.turn === turn ? { turn, text: (cur.text + text).slice(-64_000) } : { turn, text };
  buf.set(conv, next);
  subs.get(conv)?.forEach((f) => f(next.text));
}
export function resetStream(conv: string) {
  buf.delete(conv);
  subs.get(conv)?.forEach((f) => f(""));
}
export function current(conv: string) { return buf.get(conv)?.text ?? ""; }
export function subscribe(conv: string, f: Fn) {
  let s = subs.get(conv); if (!s) { s = new Set(); subs.set(conv, s); }
  s.add(f);
  return () => { s.delete(f); };
}
