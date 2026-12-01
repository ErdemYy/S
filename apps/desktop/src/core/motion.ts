// Motion helpers bound to design tokens. Reduced motion → 100 ms opacity only.
const root = document.documentElement;
export const reduced = () => (parseFloat(getComputedStyle(root).getPropertyValue("--s-motion-scale")) || 0) === 0;
const v = (n: string) => getComputedStyle(root).getPropertyValue(n).trim();
const ms = (n: string) => parseFloat(v(n)) || 0;

export type Spring = "snappy" | "smooth" | "gentle";
export function animate(el: Element, frames: Keyframe[], spring: Spring | { dur: string; ease: string } = "smooth"): Animation {
  if (reduced()) return el.animate([{ opacity: 0.35 }, { opacity: 1 }], { duration: 100, easing: "linear" });
  const [d, e] = typeof spring === "string" ? [`--s-spring-${spring}-dur`, `--s-spring-${spring}`] : [spring.dur, spring.ease];
  return el.animate(frames, { duration: ms(d), easing: v(e), fill: "both" });
}

/** Animate an element's size change (FLIP for width/height). Call measure() before the DOM change. */
export function flipSize(el: HTMLElement, spring: Spring = "gentle") {
  const a = el.getBoundingClientRect();
  return () => {
    const b = el.getBoundingClientRect();
    if (reduced() || (a.width === b.width && a.height === b.height)) return;
    const anim = animate(el, [{ width: `${a.width}px`, height: `${a.height}px` }, { width: `${b.width}px`, height: `${b.height}px` }], spring);
    anim.finished.then(() => anim.cancel()).catch(() => {});
  };
}

/** View Transition wrapper with graceful fallback. */
export function transition(update: () => void) {
  const d = document as Document & { startViewTransition?: (cb: () => void) => { finished: Promise<void>; ready: Promise<void>; updateCallbackDone: Promise<void> } };
  if (!d.startViewTransition || reduced()) { update(); return Promise.resolve(); }
  const vt = d.startViewTransition(update);
  // a newer navigation may skip this transition: every promise must be handled (no unhandled AbortError)
  vt.ready.catch(() => {}); vt.updateCallbackDone.catch(() => {});
  return vt.finished.catch(() => {});
}
