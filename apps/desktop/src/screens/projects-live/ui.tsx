// Shared pieces of the live Projects screens (Phase 04). Text is always rendered through React (escaped);
// no value from a project (name, README, manifest, remote) is ever placed into HTML as markup.
import type { ProjectStatus, RuntimeState, Tech, Confidence, GitSummary } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { stackOf, TECH_LABEL } from "../../projects/live";

/** Stable 32-bit hash of a project id → deterministic artwork. */
function hash(s: string) { let h = 2166136261; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 16777619); } return h >>> 0; }

/** Generated cover: dark "studio" artwork (same in both themes), monogram + a line pattern derived from the id.
 *  Only local, generated graphics — remote images from manifests are never loaded. */
export function Cover({ id, name, techs, big = false }: { id: string; name: string; techs: Tech[]; big?: boolean }) {
  const h = hash(id);
  const angle = (h % 6) * 30;
  const step = 14 + (h >> 4) % 10;
  const tone = 10 + ((h >> 8) % 4) * 3; // graphite 10–19 %
  const letter = (name.trim()[0] ?? "?").toLocaleUpperCase("tr-TR");
  const pid = `pc-${id}${big ? "-b" : ""}`;
  return (
    <div className={`pcover${big ? " pcover--big" : ""}`} style={{ ["--pc-l" as string]: `${tone}%` }} aria-hidden="true">
      <svg className="pcover__pattern" width="100%" height="100%" preserveAspectRatio="none">
        <defs><pattern id={pid} width={step} height={step} patternUnits="userSpaceOnUse" patternTransform={`rotate(${angle})`}><line x1="0" y1="0" x2="0" y2={step} /></pattern></defs>
        <rect width="100%" height="100%" fill={`url(#${pid})`} />
      </svg>
      <span className="pcover__mono">{letter}</span>
      <span className="pcover__stack">{stackOf(techs).slice(0, 3).map((x) => TECH_LABEL[x]).join(" · ")}</span>
    </div>
  );
}

const ST_CLASS: Record<ProjectStatus, string> = { available: "active", discovering: "planning", updating: "planning", missing: "paused", permissionDenied: "paused", unsupported: "planning", error: "paused" };
export function Status({ s }: { s: ProjectStatus }) {
  return <span className={`status status--${ST_CLASS[s]}`} data-pstatus={s}>{t(`pl.st.${s}`)}</span>;
}

export function RtBadge({ s }: { s: RuntimeState | undefined }) {
  if (!s || s === "noVerified") return null;
  return <span className={`prt prt--${s}`} title={t("pl.run.tip")}>{t(`pl.rt.${s}`)}</span>;
}

/** Cached Git state (from the last scan or Project Details read — never queried per card). */
export function GitBadge({ g }: { g: GitSummary | null | undefined }) {
  if (!g) return null;
  const label = g.state === "modified" ? t("pl.gitst.modified", { n: g.changes ?? 0 }) : t(`pl.gitst.${g.state}`);
  const tip = g.at ? `${t("pl.gitst.tip")} ${since(g.at) ?? ""}` : t("pl.gitst.never");
  return <span className={`pgit pgit--${g.state}`} data-git={g.state} title={tip}>Git · {label}</span>;
}

export function Conf({ c }: { c: Confidence }) {
  return <span className={`pconf pconf--${c}`}>{t(`pd.conf.${c}`)}</span>;
}

export function TechTags({ techs, max = 99 }: { techs: Tech[]; max?: number }) {
  const s = stackOf(techs);
  if (!s.length) return <span className="tag tag--muted">{t("pl.unknownType")}</span>;
  return <>{s.slice(0, max).map((x) => <span key={x} className="tag">{TECH_LABEL[x]}</span>)}</>;
}

/** "3 dk önce" style relative time for S-recorded timestamps (ms). */
export function since(ms: number | null | undefined): string | null {
  if (!ms) return null;
  const min = Math.max(0, Math.round((Date.now() - ms) / 60000));
  const lang = document.documentElement.lang === "en" ? "en" : "tr";
  const rtf = new Intl.RelativeTimeFormat(lang, { numeric: "auto" });
  if (min < 60) return rtf.format(-min, "minute");
  if (min < 60 * 24) return rtf.format(-Math.round(min / 60), "hour");
  return rtf.format(-Math.round(min / 1440), "day");
}
export const fmtDate = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleString(document.documentElement.lang === "en" ? "en-GB" : "tr-TR", { dateStyle: "medium", timeStyle: "short" }) : "—");
