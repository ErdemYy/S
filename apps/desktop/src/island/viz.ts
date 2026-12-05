// Phase 13 — system-output visualizer (Canvas2D). Draws only when a real analysis frame arrives from Rust
// (WASAPI loopback → FFT → bands/peaks/wave, ~30 fps while something plays). There is no animation loop of its own,
// no random motion and nothing is drawn as "live" without a frame: a silent frame draws a flat line once and stops.
import type { VizFrame, VizStyle } from "../ipc/bindings";

export interface VizOpts { style: VizStyle; color: string; dim: string; bars: number; reduced: boolean }

export class Viz {
  private ctx: CanvasRenderingContext2D | null;
  private last: VizFrame | null = null;
  private queued = false;
  constructor(private cv: HTMLCanvasElement, private o: VizOpts) {
    this.ctx = cv.getContext("2d", { alpha: true });
    this.fit();
  }
  set(o: Partial<VizOpts>) { this.o = { ...this.o, ...o }; this.fit(); this.paint(); }
  private fit() {
    const r = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.round(this.cv.clientWidth * r)), h = Math.max(1, Math.round(this.cv.clientHeight * r));
    if (this.cv.width !== w || this.cv.height !== h) { this.cv.width = w; this.cv.height = h; }
  }
  push(f: VizFrame) {
    this.last = f;
    if (this.queued) return;
    this.queued = true;
    requestAnimationFrame(() => { this.queued = false; this.paint(); });
  }
  clear() { this.last = null; this.ctx?.clearRect(0, 0, this.cv.width, this.cv.height); }

  /** Aggregate the 32 log-spaced analysis bands into `n` display bars (max of each group). */
  private group(src: number[], n: number): number[] {
    const out: number[] = [];
    const per = src.length / n;
    for (let i = 0; i < n; i++) {
      let m = 0;
      for (let j = Math.floor(i * per); j < Math.max(Math.floor(i * per) + 1, Math.floor((i + 1) * per)); j++) m = Math.max(m, src[j] ?? 0);
      out.push(m / 255);
    }
    return out;
  }

  paint() {
    const c = this.ctx; const f = this.last;
    if (!c) return;
    this.fit();
    const W = this.cv.width, H = this.cv.height;
    c.clearRect(0, 0, W, H);
    if (!f) return;
    const { style, color, dim } = this.o;
    if (f.silent) {
      // honest idle: a flat baseline, drawn once
      c.fillStyle = dim; c.fillRect(0, H - Math.max(1, H * 0.08), W, Math.max(1, H * 0.08));
      return;
    }
    if (style === "bars") {
      const n = this.o.bars;
      const v = this.group(f.bands, n), pk = this.group(f.peaks, n);
      const gap = Math.max(1, W * 0.18 / n), bw = (W - gap * (n - 1)) / n;
      for (let i = 0; i < n; i++) {
        const h = Math.max(H * 0.08, v[i] * H);
        c.fillStyle = color; c.globalAlpha = 0.95;
        roundRect(c, i * (bw + gap), H - h, bw, h, Math.min(bw / 2, 3));
        if (n > 9) { c.globalAlpha = 0.55; c.fillRect(i * (bw + gap), H - pk[i] * H - 1, bw, Math.max(1, H * 0.02)); }
      }
      c.globalAlpha = 1;
    } else if (style === "wave") {
      const w = f.wave; c.strokeStyle = color; c.lineWidth = Math.max(1, H * 0.06); c.lineJoin = "round";
      c.beginPath();
      for (let i = 0; i < w.length; i++) { const x = (i / (w.length - 1)) * W, y = H / 2 - (w[i] / 128) * (H / 2) * 0.9; if (i) c.lineTo(x, y); else c.moveTo(x, y); }
      c.stroke();
    } else if (style === "pulse") {
      const lv = f.level / 255; const r = (Math.min(W, H) / 2) * (0.35 + 0.65 * lv);
      c.fillStyle = color; c.globalAlpha = 0.25 + 0.6 * lv;
      c.beginPath(); c.arc(W / 2, H / 2, r, 0, Math.PI * 2); c.fill(); c.globalAlpha = 1;
    } else {
      // ambient glow: low-band energy drives a soft radial light
      const lows = f.bands.slice(0, 8).reduce((a, b) => a + b, 0) / (8 * 255);
      const g = c.createRadialGradient(W / 2, H / 2, 0, W / 2, H / 2, Math.max(W, H) * 0.6);
      g.addColorStop(0, color); g.addColorStop(1, "transparent");
      c.globalAlpha = 0.15 + 0.7 * Math.max(lows, f.level / 255); c.fillStyle = g; c.fillRect(0, 0, W, H); c.globalAlpha = 1;
    }
  }
}

function roundRect(c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  c.beginPath();
  c.moveTo(x + r, y); c.lineTo(x + w - r, y); c.quadraticCurveTo(x + w, y, x + w, y + r);
  c.lineTo(x + w, y + h); c.lineTo(x, y + h); c.lineTo(x, y + r); c.quadraticCurveTo(x, y, x + r, y);
  c.fill();
}
