// Phase 13 — adaptive artwork palette. The artwork is a local `data:` URL from the media session (never fetched from
// the network); it is drawn once into a 24×24 canvas and the most saturated, mid-light colour is used as a soft tint.
// Text never takes this colour (contrast stays on tokens); Signal Orange stays the accent for focus / live states.
export interface Tint { rgb: [number, number, number]; css: string }

export function extract(url: string): Promise<Tint | null> {
  return new Promise((resolve) => {
    if (!url.startsWith("data:image/")) { resolve(null); return; }
    const img = new Image();
    img.onload = () => {
      try {
        const c = document.createElement("canvas"); c.width = 24; c.height = 24;
        const x = c.getContext("2d", { willReadFrequently: true }); if (!x) { resolve(null); return; }
        x.drawImage(img, 0, 0, 24, 24);
        const d = x.getImageData(0, 0, 24, 24).data;
        let best: [number, number, number] | null = null; let score = -1;
        const sum = [0, 0, 0]; let n = 0;
        for (let i = 0; i < d.length; i += 4) {
          const r = d[i], g = d[i + 1], b = d[i + 2];
          const mx = Math.max(r, g, b), mn = Math.min(r, g, b); const l = (mx + mn) / 510; const s = mx === mn ? 0 : (mx - mn) / (255 - Math.abs(mx + mn - 255));
          sum[0] += r; sum[1] += g; sum[2] += b; n++;
          const sc = s * (1 - Math.abs(l - 0.5) * 1.6);
          if (sc > score) { score = sc; best = [r, g, b]; }
        }
        const rgb = (score > 0.18 && best) ? best : [Math.round(sum[0] / n), Math.round(sum[1] / n), Math.round(sum[2] / n)] as [number, number, number];
        resolve({ rgb, css: `rgb(${rgb[0]} ${rgb[1]} ${rgb[2]})` });
      } catch { resolve(null); }
    };
    img.onerror = () => resolve(null);
    img.src = url;
  });
}
