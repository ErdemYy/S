// Original, procedural cover compositions (SVG, 1600×1000). Not screenshots: real project
// imagery is not accessed. Each cover expresses the project's character with a restrained palette.
const W = 1600, H = 1000;
function rng(seed: number) { let s = seed >>> 0; return () => ((s = (s * 1664525 + 1013904223) >>> 0) / 2 ** 32); }
const wrap = (body: string, bg: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMidYMid slice"><rect width="${W}" height="${H}" fill="${bg}"/>${body}</svg>`;
const grain = (id: string, o = 0.07) =>
  `<filter id="${id}"><feTurbulence type="fractalNoise" baseFrequency=".9" numOctaves="2" stitchTiles="stitch"/><feColorMatrix values="0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 ${o} 0"/></filter><rect width="${W}" height="${H}" filter="url(#${id})"/>`;
const LOGO = "M19 2H7.672L3 6.672V14H17V15.672L14.672 18H5V22H16.328L21 17.328V10H7V8.328L9.328 6H19Z";

const covers: Record<string, () => string> = {
  // S — the product itself: architectural grid, cropped official mark, one Signal detail.
  s: () => {
    let grid = "";
    for (let x = 0; x <= W; x += 80) grid += `<line x1="${x}" y1="0" x2="${x}" y2="${H}" stroke="#F5F5F7" stroke-opacity="${x % 400 ? 0.035 : 0.08}"/>`;
    for (let y = 0; y <= H; y += 80) grid += `<line x1="0" y1="${y}" x2="${W}" y2="${y}" stroke="#F5F5F7" stroke-opacity="${y % 400 ? 0.035 : 0.08}"/>`;
    return wrap(`<defs><radialGradient id="sg" cx=".72" cy=".38" r=".7"><stop offset="0" stop-color="#2a2a30"/><stop offset="1" stop-color="#080809"/></radialGradient></defs>
      <rect width="${W}" height="${H}" fill="url(#sg)"/>${grid}
      <g transform="translate(760 -120) scale(52)"><path d="${LOGO}" fill="#F5F5F7" fill-opacity=".92"/></g>
      <rect x="160" y="760" width="80" height="80" fill="#FF6A3D"/>
      <text x="160" y="720" fill="#A1A1AA" font-family="JetBrains Mono, monospace" font-size="30" letter-spacing="4">PHASE 01B.1 · SPATIAL</text>
      ${grain("gS")}`, "#080809");
  },
  // AFET360 — 360° situational awareness: compass rings, bearing ticks, seismic trace.
  afet360: () => {
    const cx = 1080, cy = 520; let ticks = "", rings = "", wave = "M0 820";
    for (let a = 0; a < 360; a += 5) {
      const r1 = a % 45 ? 382 : 362, r2 = 400, t = (a * Math.PI) / 180;
      ticks += `<line x1="${cx + r1 * Math.cos(t)}" y1="${cy + r1 * Math.sin(t)}" x2="${cx + r2 * Math.cos(t)}" y2="${cy + r2 * Math.sin(t)}" stroke="#F5F5F7" stroke-opacity="${a % 45 ? 0.25 : 0.7}" stroke-width="${a % 45 ? 2 : 4}"/>`;
    }
    [90, 170, 250, 330, 470, 610].forEach((r, i) => (rings += `<circle cx="${cx}" cy="${cy}" r="${r}" fill="none" stroke="${i < 2 ? "#FF8A3D" : "#F5F5F7"}" stroke-opacity="${i < 2 ? 0.75 - i * 0.3 : 0.12}" stroke-width="${i < 2 ? 3 : 1.5}"/>`));
    const R = rng(360);
    for (let x = 0; x <= W; x += 16) { const amp = x > 700 && x < 1300 ? 140 * Math.exp(-((x - 1000) ** 2) / 30000) : 8; wave += ` L${x} ${820 + (R() - 0.5) * 2 * amp}`; }
    return wrap(`<defs><radialGradient id="ag" cx=".68" cy=".52" r=".55"><stop offset="0" stop-color="#3a1d12"/><stop offset=".6" stop-color="#140c0a"/><stop offset="1" stop-color="#0a0809"/></radialGradient></defs>
      <rect width="${W}" height="${H}" fill="url(#ag)"/>${rings}${ticks}
      <circle cx="${cx}" cy="${cy}" r="14" fill="#FF8A3D"/>
      <path d="${wave}" fill="none" stroke="#F5F5F7" stroke-opacity=".55" stroke-width="2.5"/>
      <text x="140" y="300" fill="#F5F5F7" fill-opacity=".9" font-family="Space Grotesk, sans-serif" font-size="210" font-weight="600" letter-spacing="-8">360</text>
      <text x="148" y="356" fill="#FF8A3D" font-family="JetBrains Mono, monospace" font-size="28" letter-spacing="6">N 39.92° · E 32.85°</text>
      ${grain("gA")}`, "#0a0809");
  },
  // AğNöbet — a duty network: lattice of nodes, one weekly rotation highlighted in teal.
  agnobet: () => {
    const R = rng(7); let edges = "", nodes = ""; const pts: [number, number][] = [];
    for (let r = 0; r < 7; r++) for (let c = 0; c < 12; c++) pts.push([180 + c * 115 + (R() - 0.5) * 40, 160 + r * 112 + (R() - 0.5) * 40]);
    pts.forEach(([x, y], i) => {
      const right = pts[i + 1], down = pts[i + 12];
      if (right && (i + 1) % 12) edges += `<line x1="${x}" y1="${y}" x2="${right[0]}" y2="${right[1]}" stroke="#E8F1F0" stroke-opacity=".10" stroke-width="2"/>`;
      if (down) edges += `<line x1="${x}" y1="${y}" x2="${down[0]}" y2="${down[1]}" stroke="#E8F1F0" stroke-opacity=".10" stroke-width="2"/>`;
    });
    const path = [2, 15, 28, 29, 42, 55, 56, 69, 70];
    path.forEach((p, k) => { if (k) { const [a, b] = [pts[path[k - 1]], pts[p]]; edges += `<line x1="${a[0]}" y1="${a[1]}" x2="${b[0]}" y2="${b[1]}" stroke="#4FD1C5" stroke-width="5" stroke-linecap="round"/>`; } });
    pts.forEach(([x, y], i) => { const on = path.includes(i); nodes += `<circle cx="${x}" cy="${y}" r="${on ? 13 : 6}" fill="${on ? "#4FD1C5" : "#E8F1F0"}" fill-opacity="${on ? 1 : 0.35}"/>`; });
    return wrap(`<defs><linearGradient id="ng" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#0c1615"/><stop offset="1" stop-color="#070a0a"/></linearGradient></defs>
      <rect width="${W}" height="${H}" fill="url(#ng)"/>${edges}${nodes}
      <text x="180" y="930" fill="#E8F1F0" fill-opacity=".7" font-family="JetBrains Mono, monospace" font-size="28" letter-spacing="5">PZT · SAL · ÇAR · PER · CUM · CMT · PAZ</text>
      ${grain("gN")}`, "#070a0a");
  },
  // Nöbetçi — on duty at night: radar sweep over a quiet city grid, a single lit point.
  nobetci: () => {
    const R = rng(42); let city = "";
    for (let i = 0; i < 160; i++) { const x = R() * W, y = 560 + R() * 440, w = 10 + R() * 50, h = 6 + R() * 24; city += `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="2" fill="#C9D4E8" fill-opacity="${0.04 + R() * 0.1}"/>`; }
    return wrap(`<defs>
        <radialGradient id="nb" cx=".3" cy=".25" r=".9"><stop offset="0" stop-color="#18233a"/><stop offset="1" stop-color="#06080d"/></radialGradient>
        <linearGradient id="sw" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#C9D4E8" stop-opacity="0"/><stop offset="1" stop-color="#C9D4E8" stop-opacity=".22"/></linearGradient>
      </defs>
      <rect width="${W}" height="${H}" fill="url(#nb)"/>${city}
      <g transform="translate(1040 560)">
        ${[120, 240, 360, 480].map((r) => `<circle r="${r}" fill="none" stroke="#C9D4E8" stroke-opacity=".12" stroke-width="2"/>`).join("")}
        <path d="M0 0 L480 0 A480 480 0 0 0 415.7 -240 Z" fill="url(#sw)"/>
        <line x1="0" y1="0" x2="480" y2="0" stroke="#C9D4E8" stroke-opacity=".6" stroke-width="2"/>
        <circle cx="300" cy="-120" r="11" fill="#FFB547"/><circle cx="300" cy="-120" r="30" fill="none" stroke="#FFB547" stroke-opacity=".45" stroke-width="2"/>
      </g>
      <circle cx="260" cy="210" r="62" fill="#E9EEF7" fill-opacity=".9"/><circle cx="288" cy="190" r="58" fill="#0f1627"/>
      ${grain("gT")}`, "#06080d");
  },
  // Cloud Comber — a calm game world: layered cloud bands combed into strands.
  "cloud-comber": () => {
    const R = rng(99); let bands = "", strands = "";
    const tones = ["#f3d9c8", "#e9c4b4", "#d9b2a8", "#b7a3ad", "#8d8aa3", "#5f6b86"];
    tones.forEach((c, i) => { const y = 180 + i * 120; bands += `<path d="M-50 ${y} C 300 ${y - 70} 600 ${y + 60} 900 ${y - 10} S 1400 ${y - 80} 1700 ${y + 10} V ${H + 50} H -50 Z" fill="${c}"/>`; });
    for (let x = 60; x < W; x += 26) { const len = 60 + R() * 120, y = 140 + R() * 80; strands += `<line x1="${x}" y1="${y}" x2="${x + 10}" y2="${y + len}" stroke="#fff6ef" stroke-opacity=".35" stroke-width="3" stroke-linecap="round"/>`; }
    return wrap(`<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f7e7da"/><stop offset="1" stop-color="#eac9b6"/></linearGradient></defs>
      <rect width="${W}" height="${H}" fill="url(#sky)"/>${strands}${bands}
      <circle cx="1240" cy="190" r="70" fill="#fff7f0"/>
      <rect x="0" y="${H - 160}" width="${W}" height="160" fill="#3f4a63"/>
      ${grain("gC", 0.05)}`, "#f3d9c8");
  },
  // Wrong Floor — an elevator panel that is (almost) right: one floor is wrong.
  "wrong-floor": () => {
    let floors = "";
    const labels = ["7", "6", "5", "4", "4", "2", "1"];
    labels.forEach((l, i) => {
      const y = 120 + i * 112, wrong = i === 4;
      floors += `<rect x="860" y="${y}" width="560" height="88" rx="10" fill="${wrong ? "#F5C84C" : "#1d1c1a"}" stroke="#F5C84C" stroke-opacity="${wrong ? 1 : 0.25}" stroke-width="2"/>
        <text x="900" y="${y + 62}" fill="${wrong ? "#1a1606" : "#F5C84C"}" fill-opacity="${wrong ? 1 : 0.8}" font-family="JetBrains Mono, monospace" font-size="54" font-weight="700">${l}</text>
        <rect x="1340" y="${y + 24}" width="40" height="40" rx="20" fill="${wrong ? "#1a1606" : "#F5C84C"}" fill-opacity="${wrong ? 1 : 0.15}"/>`;
    });
    return wrap(`<defs><linearGradient id="wf" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#14130f"/><stop offset="1" stop-color="#0b0a08"/></linearGradient></defs>
      <rect width="${W}" height="${H}" fill="url(#wf)"/>
      <rect x="140" y="120" width="560" height="760" rx="6" fill="none" stroke="#F5C84C" stroke-opacity=".18" stroke-width="2"/>
      <line x1="420" y1="120" x2="420" y2="880" stroke="#F5C84C" stroke-opacity=".18" stroke-width="2"/>
      <text x="180" y="520" fill="#F5C84C" font-family="Space Grotesk, sans-serif" font-size="96" font-weight="600" letter-spacing="-3">WRONG</text>
      <text x="180" y="610" fill="#F5C84C" fill-opacity=".5" font-family="Space Grotesk, sans-serif" font-size="96" font-weight="600" letter-spacing="-3">FLOOR</text>
      ${floors}
      ${grain("gW")}`, "#0b0a08");
  },
};

const cache = new Map<string, string>();
/** Object URL for a project's cover (cached). */
export function coverUrl(id: string): string {
  if (!cache.has(id)) {
    const svg = (covers[id] ?? covers.s)();
    cache.set(id, URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" })));
  }
  return cache.get(id)!;
}
