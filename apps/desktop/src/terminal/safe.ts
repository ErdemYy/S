// Pure rules of the terminal window (unit-tested).

/** Text from the clipboard, made safe to hand to a shell: no escape sequences or other control characters, so pasted
 *  text cannot leave "bracketed paste" or press keys, and no invisible direction changes. Line breaks and tabs stay. */
export function cleanPaste(s: string): string {
  return s.replace(/\r\n?/g, "\n").replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]/g, "");
}
/** A line break runs what stands before it, so the user sees the text first. */
export const needsConfirm = (s: string) => s.includes("\n");

/** Cut text into pieces S accepts in one write, never inside a surrogate pair. */
export function chunks(s: string, max = 8000): string[] {
  const out: string[] = [];
  for (let i = 0; i < s.length;) {
    let e = Math.min(i + max, s.length);
    const c = s.charCodeAt(e - 1);
    if (e < s.length && c >= 0xd800 && c <= 0xdbff) e--;
    out.push(s.slice(i, e)); i = e;
  }
  return out;
}

export type Panes = { ids: (string | null)[]; active: number };
/** Show a session: in the active pane, or focus the pane that already shows it. */
export function place(p: Panes, id: string): Panes {
  const at = p.ids.indexOf(id);
  return at >= 0 ? { ...p, active: at } : { ids: p.ids.map((x, i) => (i === p.active ? id : x)), active: p.active };
}
/** Drop sessions that no longer exist. A single empty pane takes the first session; an empty half of a split closes. */
export function prune(p: Panes, all: string[]): Panes {
  const ids = p.ids.filter((x, i) => x && all.includes(x) && p.ids.indexOf(x) === i);
  if (!ids.length) return { ids: [all[0] ?? null], active: 0 };
  return { ids, active: Math.max(0, ids.indexOf(p.ids[p.active])) };
}
