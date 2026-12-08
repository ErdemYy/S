// S Remote — phone client (Phase 17, ADR-0027). Served by S's own loopback listener through the user's private HTTPS
// proxy. Plain React, no third-party UI kit; all colours/type/spacing from design tokens. The page holds no secret:
// the pairing secret from the QR fragment lives in memory only for the claim and is removed from the address bar at
// once; credentials are HttpOnly cookies. Nothing sensitive is written to localStorage (only language and theme).
import "../../../../design/tokens/tokens.css";
import "./remote.css";
import { StrictMode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { ApiError, AuthState, StreamState, get, idemKey, openStream, post, setAuthHandler } from "./api";
import { Lang, getLang, setLang, t, has as has2 } from "./i18n";

type J = Record<string, any>; // eslint-disable-line @typescript-eslint/no-explicit-any
type Session = { device: { id: string; name: string }; scopes: string[]; serverTime: number };

// ── preferences (non-sensitive only) ──
const PREF_LANG = "s-remote-lang";
const PREF_THEME = "s-remote-theme";
const PREF_VOICE = "s-remote-voice";
const PREF_SPEAK = "s-remote-speak";
const pref = (k: string) => {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
};
const setPref = (k: string, v: string) => {
  try {
    localStorage.setItem(k, v);
  } catch {
    /* private mode */
  }
};
setLang((pref(PREF_LANG) as Lang) ?? (navigator.language.toLowerCase().startsWith("tr") ? "tr" : "en"));
function applyTheme(v: string | null) {
  if (v === "dark" || v === "light") document.documentElement.dataset.theme = v;
  else delete document.documentElement.dataset.theme;
}
applyTheme(pref(PREF_THEME));

// The pairing secret is read once and removed from the URL before anything else runs (no history, no referrer).
const PAIR = (() => {
  const h = location.hash;
  if (!h.startsWith("#pair=")) return null;
  const v = h.slice(6);
  history.replaceState(null, "", "/");
  return /^[0-9a-f]{32}\.[0-9a-f]{64}$/.test(v) ? v : "invalid";
})();

// ── small helpers ──
const has = (s: Session | null, scope: string) => !!s?.scopes.includes(scope);
const clock = (ms: number) => new Date(ms).toLocaleTimeString(getLang(), { hour: "2-digit", minute: "2-digit" });
const fmtDur = (ms: number) => {
  const m = Math.max(0, Math.round(ms / 60000));
  return m >= 60 ? `${Math.floor(m / 60)}:${String(m % 60).padStart(2, "0")}` : `${m} dk`.replace("dk", getLang() === "tr" ? "dk" : "min");
};
const bytes = (v?: number | null) => {
  if (v == null) return t("common.notSampled");
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let x = v;
  while (x >= 1024 && i < u.length - 1) {
    x /= 1024;
    i++;
  }
  return `${x.toFixed(x >= 10 || i === 0 ? 0 : 1)} ${u[i]}`;
};
const metric = (m: J | null | undefined, unit = "%") => (m && typeof m.v === "number" ? `${Math.round(m.v)}${unit}` : m?.s === "unavailable" ? t("common.unavailable") : t("common.notSampled"));
function errText(e: unknown): string {
  if (e instanceof ApiError) {
    if (e.status === 0) return t("err.offline");
    if (e.status === 429) return t("err.rateLimited");
    const map: Record<string, string> = {
      localRequired: "err.localRequired", approvalExpired: "err.expired", "rmt.err.expired": "err.expired", "rmt.err.stale": "err.stale", "rmt.err.changed": "err.stale", "rmt.err.automationInvalid": "auto.invalid",
      "rmt.err.busy": "err.busy", "rmt.err.assistantSetup": "err.assistantSetup", knowledgeOff: "err.knowledgeOff", "rmt.err.noMedia": "err.noMedia", scope: "common.noScope",
    };
    if (map[e.code]) return t(map[e.code]);
  }
  return t("err.generic");
}

// ── routing (hash) ──
function useRoute(): [string[], (r: string) => void] {
  const parse = () => location.hash.replace(/^#\/?/, "").split("/").filter(Boolean);
  const [r, setR] = useState(parse);
  useEffect(() => {
    const f = () => setR(parse());
    addEventListener("hashchange", f);
    return () => removeEventListener("hashchange", f);
  }, []);
  return [r.length ? r : ["home"], (to) => (location.hash = `#/${to}`)];
}

// ── data loading with "changed" refresh and stale marking ──
type Load<T> = { data: T | null; err: unknown; at: number; reload: () => void; loading: boolean };
function useLoad<T>(path: string | null, tick: number): Load<T> {
  const [st, setSt] = useState<{ data: T | null; err: unknown; at: number; loading: boolean }>({ data: null, err: null, at: 0, loading: true });
  const [n, setN] = useState(0);
  useEffect(() => {
    if (!path) return;
    let live = true;
    setSt((s) => ({ ...s, loading: true }));
    get<T>(path).then(
      (d) => live && setSt({ data: d, err: null, at: Date.now(), loading: false }),
      (e) => live && setSt((s) => ({ ...s, err: e, loading: false })),
    );
    return () => {
      live = false;
    };
  }, [path, tick, n]);
  return { ...st, reload: () => setN((x) => x + 1) };
}

// ── UI atoms ──
function Card(p: { title?: string; children: React.ReactNode; onClick?: () => void; aside?: React.ReactNode }) {
  const inner = (
    <>
      {(p.title || p.aside) && (
        <div className="card-h">
          {p.title && <h2>{p.title}</h2>}
          {p.aside}
        </div>
      )}
      {p.children}
    </>
  );
  return p.onClick ? (
    <button className="card card-btn" onClick={p.onClick}>
      {inner}
    </button>
  ) : (
    <section className="card">{inner}</section>
  );
}
function Row(p: { k: string; v: React.ReactNode }) {
  return (
    <div className="row">
      <span className="muted">{p.k}</span>
      <span className="mono">{p.v}</span>
    </div>
  );
}
function Err(p: { e: unknown; retry?: () => void }) {
  if (!p.e) return null;
  return (
    <div className="err" role="alert">
      <span>{errText(p.e)}</span>
      {p.retry && (
        <button className="btn ghost" onClick={p.retry}>
          {t("conn.retry")}
        </button>
      )}
    </div>
  );
}
function Stale(p: { at: number; stream: StreamState }) {
  if (p.stream === "live" || !p.at) return null;
  return <p className="stale">{t("conn.stale", { t: clock(p.at) })}</p>;
}
function Page(p: { title: string; back?: () => void; children: React.ReactNode; aside?: React.ReactNode }) {
  useEffect(() => {
    document.title = `${p.title} · S Remote`;
  }, [p.title]);
  return (
    <main className="page">
      <header className="page-h">
        {p.back && (
          <button className="btn ghost back" onClick={p.back} aria-label={t("common.back")}>
            ‹
          </button>
        )}
        <h1>{p.title}</h1>
        {p.aside}
      </header>
      {p.children}
    </main>
  );
}
const NoScope = () => <p className="note">{t("common.noScope")}</p>;

// ── pairing ──
function Pairing(p: { secret: string | null; auth: AuthState | null; onPaired: () => void }) {
  const [name, setName] = useState(() => (/iphone/i.test(navigator.userAgent) ? "iPhone" : /android/i.test(navigator.userAgent) ? "Android" : ""));
  const [phase, setPhase] = useState<"form" | "code" | "denied" | "expired" | "used" | "invalid">(p.secret === "invalid" ? "invalid" : "form");
  const [code, setCode] = useState("");
  const [err, setErr] = useState<unknown>(null);
  const secret = useRef(p.secret === "invalid" ? null : p.secret);
  useEffect(() => {
    if (phase !== "code") return;
    const id = setInterval(async () => {
      try {
        const r = await get<{ state: string }>("pair/status");
        if (r.state === "approved") {
          clearInterval(id);
          p.onPaired();
        } else if (r.state === "denied") setPhase("denied");
      } catch (e) {
        if (e instanceof ApiError && (e.status === 410 || e.status === 401)) {
          clearInterval(id);
          setPhase("expired");
        }
      }
    }, 2000);
    return () => clearInterval(id);
  }, [phase, p]);
  const claim = async () => {
    if (!secret.current || !name.trim()) return;
    setErr(null);
    try {
      const r = await post<{ code: string }>("pair/claim", { pairing: secret.current, name: name.trim() });
      secret.current = null; // single use: never kept after the claim
      setCode(r.code);
      setPhase("code");
    } catch (e) {
      if (e instanceof ApiError && e.status === 410) setPhase("expired");
      else if (e instanceof ApiError && e.status === 409) setPhase("used");
      else if (e instanceof ApiError && e.code === "pairingInvalid") setPhase("invalid");
      else setErr(e);
    }
  };
  const msg = p.auth ? t(`auth.${p.auth}`) : null;
  return (
    <main className="page pair">
      <img className="brand" src="/icon-192.png" alt="" width={64} height={64} />
      <h1>{t("pair.title")}</h1>
      {msg && phase === "form" && !secret.current && <p className="note">{msg}</p>}
      {phase === "form" && !secret.current && <p>{t("pair.intro")}</p>}
      {phase === "form" && secret.current && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void claim();
          }}
        >
          <label htmlFor="dn">{t("pair.name")}</label>
          <input id="dn" value={name} maxLength={40} placeholder={t("pair.namePh")} onChange={(e) => setName(e.target.value)} autoComplete="off" />
          <button className="btn primary" disabled={!name.trim()}>
            {t("pair.start")}
          </button>
          <p className="small muted">{t("pair.privacy")}</p>
        </form>
      )}
      {phase === "code" && (
        <>
          <p>{t("pair.code")}</p>
          <p className="code mono" aria-live="polite">
            {code.slice(0, 3)} {code.slice(3)}
          </p>
          <p className="small muted">{t("pair.codeNote")}</p>
          <p className="muted">{t("pair.waiting")}</p>
        </>
      )}
      {["denied", "expired", "used", "invalid"].includes(phase) && <p className="note">{t(`pair.${phase}`)}</p>}
      <Err e={err} />
    </main>
  );
}

// ── screens ──
type Ctx = { s: Session; tick: number; stream: StreamState; go: (r: string) => void; sys: J | null; refresh: () => void; toast: (m: string) => void };

function Home({ c }: { c: Ctx }) {
  const h = useLoad<J>("home", c.tick);
  const d = h.data?.data ?? {};
  return (
    <Page title={t("home.title")}>
      <Err e={h.err} retry={h.reload} />
      <Stale at={h.at} stream={c.stream} />
      {h.data?.approvals > 0 && (
        <Card onClick={() => c.go("approvals")}>
          <p className="accent">{t("home.approvals", { n: h.data!.approvals })}</p>
        </Card>
      )}
      {d.system && (
        <Card title={t("home.system")} onClick={() => c.go("system")}>
          <Row k={t("sys.cpu")} v={metric(c.sys?.cpu?.total ?? d.system.cpu)} />
          <Row k={t("sys.mem")} v={metric(c.sys?.memory?.usedPct ?? d.system.memUsedPct)} />
          {d.system.battery && <Row k={t("sys.battery")} v={`${d.system.battery.percent ?? "—"}%${d.system.battery.charging ? " · " + t("sys.charging") : ""}`} />}
        </Card>
      )}
      {d.ai && (
        <Card title={t("home.ai")} onClick={() => c.go("ai")}>
          <Row k={t("ai.state.running")} v={t("home.activeAi", { n: d.ai.active })} />
          <Row k={t("ai.state.awaitingApproval")} v={t("home.awaiting", { n: d.ai.awaitingApproval })} />
          {d.ai.waitingUser > 0 && <Row k="" v={t("home.waitingUser", { n: d.ai.waitingUser })} />}
        </Card>
      )}
      {d.focus && (
        <Card title={t("home.focus")} onClick={() => c.go("focus")}>
          <FocusLine f={d.focus} />
        </Card>
      )}
      {d.media && (
        <Card title={t("home.media")} onClick={() => c.go("controls")}>
          <p>{d.media.current ? `${d.media.current.title || "—"} · ${d.media.current.artist || d.media.current.app}` : t("ctl.noMedia")}</p>
        </Card>
      )}
      {(h.data?.notifications?.length ?? 0) > 0 && (
        <Card title={t("home.notes")} onClick={() => c.go("notifications")}>
          {h.data!.notifications.map((n: J) => (
            <NoteRow key={n.seq} n={n} />
          ))}
        </Card>
      )}
    </Page>
  );
}

function NoteRow({ n }: { n: J }) {
  return (
    <div className="row">
      <span>
        {t(n.key)}
        {n.detail ? ` · ${n.detail}` : ""}
      </span>
      <span className="muted small">
        {clock(n.at)}
        {n.quiet ? ` · ${t("notes.quiet")}` : ""}
      </span>
    </div>
  );
}

function FocusLine({ f }: { f: J }) {
  if (!f.state || f.state === "idle" || f.state === "completed" || f.state === "cancelled") return <p className="muted">{t("focus.idle")}</p>;
  const left = f.plannedMs != null ? f.plannedMs - f.activeMs : null;
  return (
    <p>
      <span className="mono big">{fmtDur(left ?? f.activeMs)}</span> <span className="muted">{left != null ? t("focus.left", { t: "" }) : t("focus.elapsed", { t: "" })}</span>
      {!f.ticking && <span className="muted"> · {t("focus.pause")}</span>}
    </p>
  );
}

function System({ c }: { c: Ctx }) {
  const h = useLoad<J>(has(c.s, "systemRead") ? "system" : null, c.tick);
  if (!has(c.s, "systemRead")) return <Page title={t("sys.title")} back={() => c.go("home")}><NoScope /></Page>;
  const d = h.data ?? {};
  const f = c.sys;
  return (
    <Page title={t("sys.title")} back={() => c.go("home")} aside={c.stream === "live" && f ? <span className="pill live">{t("sys.live")}</span> : undefined}>
      <Err e={h.err} retry={h.reload} />
      <Stale at={f?.at ?? h.at} stream={c.stream} />
      {f?.disabled && <p className="note">{t("sys.disabled")}</p>}
      <Card>
        <Row k={t("sys.cpu")} v={metric(f?.cpu?.total ?? d.cpu)} />
        {f?.cpu?.temp?.v != null && <Row k={t("sys.temp")} v={metric(f.cpu.temp, "°C")} />}
        <Row k={t("sys.mem")} v={metric(f?.memory?.usedPct ?? d.memUsedPct)} />
        {f?.memory && <Row k="" v={`${bytes(f.memory.used?.v)} / ${bytes(f.memory.total?.v)}`} />}
      </Card>
      {(f?.gpu ?? []).map((g: J, i: number) => (
        <Card key={i} title={`${t("sys.gpu")} · ${g.name}`}>
          <Row k="%" v={metric(g.util)} />
          {g.temp?.v != null && <Row k={t("sys.temp")} v={metric(g.temp, "°C")} />}
        </Card>
      ))}
      <Card title={t("sys.disk")}>
        {(d.volumes ?? []).map((v: J) => (
          <Row key={v.root} k={`${v.root}${v.label ? " " + v.label : ""}`} v={`${metric(v.usedPct)} · ${t("sys.free", { v: bytes(v.free?.v) })}`} />
        ))}
        {!(d.volumes ?? []).length && <p className="muted">{t("common.notSampled")}</p>}
      </Card>
      {f?.network && (
        <Card title={t("sys.net")}>
          <Row k="↓" v={f.network.rx != null ? `${bytes(f.network.rx)}/s` : t("common.notSampled")} />
          <Row k="↑" v={f.network.tx != null ? `${bytes(f.network.tx)}/s` : t("common.notSampled")} />
        </Card>
      )}
      {d.battery && (
        <Card title={t("sys.battery")}>
          <Row k="%" v={d.battery.percent ?? t("common.unknown")} />
          <Row k="" v={d.battery.charging ? t("sys.charging") : d.battery.ac ? t("sys.onAc") : ""} />
        </Card>
      )}
      {(d.alerts ?? []).length > 0 && (
        <Card title={t("sys.alerts")}>
          {d.alerts.map((a: string) => (
            <p key={a} className="warn">
              {a}
            </p>
          ))}
        </Card>
      )}
    </Page>
  );
}

const stateText = (s: string) => t(`ai.state.${s}`);

function AiList({ c }: { c: Ctx }) {
  const h = useLoad<J>(has(c.s, "aiRead") ? "ai/tasks" : null, c.tick);
  if (!has(c.s, "aiRead")) return <Page title={t("ai.title")}><NoScope /></Page>;
  return (
    <Page
      title={t("ai.title")}
      aside={
        has(c.s, "aiPlan") ? (
          <button className="btn" onClick={() => c.go("ai/new")}>
            {t("ai.new")}
          </button>
        ) : undefined
      }
    >
      <Err e={h.err} retry={h.reload} />
      <Stale at={h.at} stream={c.stream} />
      {h.data && !h.data.tasks.length && <p className="muted">{t("ai.empty")}</p>}
      {(h.data?.tasks ?? []).map((x: J) => (
        <Card key={x.id} onClick={() => c.go(`ai/${x.id}`)}>
          <div className="row">
            <strong className="ellipsis">{x.title}</strong>
            <span className={`pill st-${x.state}`}>{stateText(x.state)}</span>
          </div>
          <p className="small muted">
            {x.provider} · {x.project ?? "—"}
          </p>
        </Card>
      ))}
    </Page>
  );
}

function AiTask({ c, id }: { c: Ctx; id: string }) {
  const h = useLoad<J>(`ai/tasks/${encodeURIComponent(id)}`, c.tick);
  const [err, setErr] = useState<unknown>(null);
  const x = h.data;
  const plan = async () => {
    setErr(null);
    try {
      await post(`ai/tasks/${encodeURIComponent(id)}/plan`, {});
      c.go("approvals");
    } catch (e) {
      setErr(e);
    }
  };
  const cancel = async () => {
    setErr(null);
    try {
      await post(`ai/tasks/${encodeURIComponent(id)}/cancel`, {});
      h.reload();
    } catch (e) {
      setErr(e);
    }
  };
  return (
    <Page title={x?.title ?? t("ai.title")} back={() => c.go("ai")}>
      <Err e={h.err ?? err} retry={h.reload} />
      <Stale at={h.at} stream={c.stream} />
      {x && (
        <>
          <Card>
            <Row k="" v={<span className={`pill st-${x.state}`}>{stateText(x.state)}</span>} />
            <Row k={t("ai.provider")} v={x.provider} />
            <Row k={t("ai.project")} v={x.project ?? "—"} />
          </Card>
          <Card title={t("ai.prompt")}>
            <p className="pre">{x.instructions || x.objective}</p>
          </Card>
          {x.result && (
            <Card title={t("ai.result")}>
              <p className="small muted">{t("ai.aiSays")}</p>
              <p className="pre">{x.result.summary}</p>
              <p className="small">{t("ai.changedFiles", { n: x.result.changedFiles })}</p>
            </Card>
          )}
          <div className="actions">
            {has(c.s, "aiExecute") && ["draft", "awaitingApproval", "failed", "cancelled", "interrupted"].includes(x.state) && (
              <button className="btn primary" onClick={plan}>
                {t("ai.run")}
              </button>
            )}
            {has(c.s, "aiExecute") && ["queued", "running", "starting", "waitingForDependency", "preparingWorkspace"].includes(x.state) && !x.cancelRequested && (
              <button className="btn" onClick={cancel}>
                {t("ai.cancel")}
              </button>
            )}
          </div>
        </>
      )}
    </Page>
  );
}

const TASK_TYPES = ["general", "codeReview", "research", "documentation", "frontend", "backend", "testing", "securityReview", "gameDev", "design"];
function AiNew({ c }: { c: Ctx }) {
  const projects = useLoad<J[]>(has(c.s, "projectRead") ? "projects" : null, 0);
  const [f, setF] = useState({ title: "", prompt: "", provider: "claude", projectId: "", taskType: "general" });
  const [err, setErr] = useState<unknown>(null);
  const key = useMemo(idemKey, []);
  if (!has(c.s, "aiPlan")) return <Page title={t("ai.new")} back={() => c.go("ai")}><NoScope /></Page>;
  const save = async () => {
    setErr(null);
    try {
      const r = await post<J>("ai/drafts", f, key);
      c.go(`ai/${r.id}`);
    } catch (e) {
      setErr(e);
    }
  };
  return (
    <Page title={t("ai.new")} back={() => c.go("ai")}>
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
      >
        <label htmlFor="ti">{t("ai.draftTitle")}</label>
        <input id="ti" maxLength={120} value={f.title} onChange={(e) => setF({ ...f, title: e.target.value })} />
        <label htmlFor="pr">{t("ai.prompt")}</label>
        <textarea id="pr" rows={6} maxLength={8000} value={f.prompt} onChange={(e) => setF({ ...f, prompt: e.target.value })} />
        <label htmlFor="pv">{t("ai.provider")}</label>
        <select id="pv" value={f.provider} onChange={(e) => setF({ ...f, provider: e.target.value })}>
          <option value="claude" lang="en">Claude Code</option>
          <option value="codex" lang="en">Codex</option>
        </select>
        <label htmlFor="pj">{t("ai.project")}</label>
        <select id="pj" value={f.projectId} onChange={(e) => setF({ ...f, projectId: e.target.value })}>
          <option value="">—</option>
          {(projects.data ?? []).map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
        <label htmlFor="tt">{t("ai.type")}</label>
        <select id="tt" value={f.taskType} onChange={(e) => setF({ ...f, taskType: e.target.value })}>
          {TASK_TYPES.map((x) => (
            <option key={x} value={x}>
              {t(`ai.type.${x}`)}
            </option>
          ))}
        </select>
        <p className="small muted">{t("ai.draftNote")}</p>
        <Err e={err} />
        <button className="btn primary" disabled={!f.title.trim() || !f.prompt.trim() || !f.projectId}>
          {t("ai.save")}
        </button>
      </form>
    </Page>
  );
}

function Countdown({ at }: { at: number }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  return <span className="small muted">{t("common.expiresIn", { s: Math.max(0, Math.round((at - now) / 1000)) })}</span>;
}

function ApprovalCard({ a, done }: { a: J; done: (msg: string) => void }) {
  const [err, setErr] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const key = useMemo(idemKey, []);
  const rkey = useMemo(idemKey, []);
  const s = a.summary ?? {};
  const decide = async (decision: "approve" | "reject") => {
    setBusy(true);
    setErr(null);
    try {
      await post(`approvals/${a.id}`, { decision, target: a.target, kind: a.kind }, decision === "approve" ? key : rkey);
      done(t(decision === "approve" ? "appr.done" : "appr.rejected"));
    } catch (e) {
      setErr(e);
      setBusy(false);
    }
  };
  return (
    <Card title={t(`appr.k.${a.kind}`)} aside={<Countdown at={a.expiresAt} />}>
      {a.kind === "aiRun" &&
        (s.tasks ?? []).map((x: J, i: number) => (
          <div key={i}>
            <Row k={x.provider} v={x.project ?? "—"} />
            <p className="small muted">{t("appr.exactPrompt")}</p>
            <p className="pre">{x.prompt}</p>
          </div>
        ))}
      {a.kind === "appLaunch" && <p>{s.label}</p>}
      {a.kind === "workspace" && (
        <>
          <p>{s.name}</p>
          {(s.steps ?? []).map((x: J, i: number) => (
            <p key={i} className={x.skipped ? "muted small" : "small"}>
              {x.label}
              {x.skipped ? ` — ${t("appr.skipped")}` : ""}
            </p>
          ))}
        </>
      )}
      {a.kind === "automationRun" && (
        <>
          <p>{s.name}</p>
          <p className="small">
            {t("appr.steps", { n: s.steps })} · {t("appr.risk", { r: s.maxRisk })}
          </p>
        </>
      )}
      {a.kind === "assistantPlan" && (
        <>
          <p>{s.title || (s.titleKey ?? "")}</p>
          <p className="small">{t("appr.risk", { r: s.risk })}</p>
          {(s.steps ?? []).map((x: J, i: number) => (
            <p key={i} className="small mono">
              {x.tool}
            </p>
          ))}
        </>
      )}
      {a.kind === "assistantSend" && (
        <p className="small">
          <span lang="en">{s.provider}</span> · {s.model} · {t("appr.chars", { n: s.chars })}
        </p>
      )}
      {(s.warnings ?? []).length > 0 && <p className="small warn">{s.warnings.length} ⚠</p>}
      <Err e={err} />
      <div className="actions">
        <button className="btn primary" disabled={busy} onClick={() => decide("approve")}>
          {t("common.approve")}
        </button>
        <button className="btn" disabled={busy} onClick={() => decide("reject")}>
          {t("common.reject")}
        </button>
      </div>
    </Card>
  );
}

function Approvals({ c }: { c: Ctx }) {
  const h = useLoad<{ approvals: J[] }>("approvals", c.tick);
  return (
    <Page title={t("appr.title")} back={() => c.go("home")}>
      <p className="small muted">
        {t("appr.note")} {t("appr.noVoice")}
      </p>
      <Err e={h.err} retry={h.reload} />
      {h.data && !h.data.approvals.length && <p className="muted">{t("appr.empty")}</p>}
      {(h.data?.approvals ?? []).map((a) => (
        <ApprovalCard
          key={a.id}
          a={a}
          done={(m) => {
            c.toast(m);
            h.reload();
          }}
        />
      ))}
    </Page>
  );
}

// browser speech recognition (optional, off by default, push-to-talk only; text is editable and never auto-sent)
type Rec = { lang: string; interimResults: boolean; continuous: boolean; start(): void; stop(): void; abort(): void; onresult: ((e: J) => void) | null; onend: (() => void) | null; onerror: (() => void) | null };
const RecCtor: (new () => Rec) | undefined = (window as J).SpeechRecognition ?? (window as J).webkitSpeechRecognition;

function Assistant({ c }: { c: Ctx }) {
  const [conv, setConv] = useState<string | null>(null);
  const [msgs, setMsgs] = useState<J[]>([]);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [err, setErr] = useState<unknown>(null);
  const [voiceOn, setVoiceOn] = useState(pref(PREF_VOICE) === "1");
  const [speakOn, setSpeakOn] = useState(pref(PREF_SPEAK) === "1");
  const [listening, setListening] = useState(false);
  const rec = useRef<Rec | null>(null);
  const spoken = useRef(0);
  const poll = useCallback(
    async (id: string) => {
      for (let i = 0; i < 60; i++) {
        try {
          const r = await get<J>(`assistant/conversations/${id}`);
          const data = r.data ?? r;
          setMsgs(data.messages ?? []);
          if (r.approvals?.length) setNote(t("asst.plan"));
          const last = (data.messages ?? []).at(-1);
          if (last && last.role === "assistant") {
            if (speakOn && last.seq > spoken.current && "speechSynthesis" in window) {
              spoken.current = last.seq;
              const u = new SpeechSynthesisUtterance(last.text);
              u.lang = getLang() === "tr" ? "tr-TR" : "en-US";
              speechSynthesis.speak(u);
            }
            break;
          }
        } catch (e) {
          setErr(e);
          break;
        }
        await new Promise((r) => setTimeout(r, 1500));
      }
      setBusy(false);
    },
    [speakOn],
  );
  if (!has(c.s, "assistant")) return <Page title={t("asst.title")}><NoScope /></Page>;
  const send = async () => {
    const v = text.trim();
    if (!v) return;
    setBusy(true);
    setErr(null);
    setNote(null);
    try {
      const r = await post<J>("assistant/send", { conversationId: conv, text: v, lang: getLang() });
      setText("");
      const d = r.data ?? r;
      if (d.state === "needsConsent") {
        setNote(t("asst.consent"));
        setBusy(false);
        return;
      }
      setConv(d.conversationId);
      setMsgs((m) => [...m, { seq: -Date.now(), role: "user", text: v }]);
      void poll(d.conversationId);
    } catch (e) {
      setErr(e);
      setBusy(false);
    }
  };
  const startVoice = () => {
    if (!RecCtor || listening) return;
    const r = new RecCtor();
    r.lang = getLang() === "tr" ? "tr-TR" : "en-US";
    r.interimResults = true;
    r.continuous = false;
    r.onresult = (e: J) => {
      let s = "";
      for (let i = 0; i < e.results.length; i++) s += e.results[i][0].transcript;
      setText(s);
    };
    r.onend = () => setListening(false);
    r.onerror = () => setListening(false);
    rec.current = r;
    setListening(true);
    r.start();
  };
  const stopVoice = () => rec.current?.stop();
  return (
    <Page
      title={t("asst.title")}
      aside={
        <button
          className="btn ghost"
          onClick={() => {
            setConv(null);
            setMsgs([]);
            setNote(null);
          }}
        >
          {t("asst.new")}
        </button>
      }
    >
      <p className="small muted">{t("asst.scopeNote")}</p>
      <div className="chat" aria-live="polite">
        {msgs.map((m) => (
          <div key={m.seq} className={`msg ${m.role}`}>
            {m.text && <p className="pre">{m.text}</p>}
            {m.meta?.local && <LocalAnswer a={m.meta.local} />}
          </div>
        ))}
        {busy && <p className="muted small">{t("asst.thinking")}</p>}
      </div>
      {note && (
        <button className="note link" onClick={() => c.go("approvals")}>
          {note}
        </button>
      )}
      <Err e={err} />
      <form
        className="composer"
        onSubmit={(e) => {
          e.preventDefault();
          void send();
        }}
      >
        <textarea rows={2} maxLength={4000} value={text} placeholder={t("asst.ph")} onChange={(e) => setText(e.target.value)} aria-label={t("asst.ph")} />
        <div className="actions">
          {voiceOn && RecCtor && (
            <button
              type="button"
              className={`btn ${listening ? "primary" : ""}`}
              onPointerDown={startVoice}
              onPointerUp={stopVoice}
              onPointerLeave={stopVoice}
              aria-label={t("voice.hold")}
            >
              {listening ? t("voice.listening") : t("voice.hold")}
            </button>
          )}
          <button className="btn primary" disabled={busy || !text.trim()}>
            {t("common.send")}
          </button>
        </div>
      </form>
      <details className="voice">
        <summary>{voiceOn ? t("voice.hold") : t("voice.off")}</summary>
        <p className="small muted">{t("voice.privacy")}</p>
        {RecCtor ? (
          <label className="check">
            <input
              type="checkbox"
              checked={voiceOn}
              onChange={(e) => {
                setVoiceOn(e.target.checked);
                setPref(PREF_VOICE, e.target.checked ? "1" : "0");
              }}
            />
            {t("voice.enable")}
          </label>
        ) : (
          <p className="small">{t("voice.unsupported")}</p>
        )}
        {"speechSynthesis" in window && (
          <label className="check">
            <input
              type="checkbox"
              checked={speakOn}
              onChange={(e) => {
                setSpeakOn(e.target.checked);
                setPref(PREF_SPEAK, e.target.checked ? "1" : "0");
              }}
            />
            {t("voice.speak")}
          </label>
        )}
      </details>
    </Page>
  );
}

// S's local (rule-based) answers carry typed rows; labels the phone knows are translated, others shown as data
function LocalAnswer({ a }: { a: J }) {
  const label = (k: string) => (has2(k) ? t(k) : k.split(".").pop() ?? k);
  return (
    <div>
      <p className="small muted">{a.key === "asl.a.unknown" ? t("asst.unknown") : t("asst.local")}</p>
      {(a.rows ?? []).map((r: J, i: number) => (
        <Row key={i} k={r.literal ? r.k : label(r.k)} v={r.v} />
      ))}
    </div>
  );
}

function Controls({ c }: { c: Ctx }) {
  const home = useLoad<J>("home", c.tick);
  const apps = useLoad<J[]>(has(c.s, "appLaunch") ? "apps" : null, 0);
  const ws = useLoad<J[]>(has(c.s, "workspace") ? "workspaces" : null, 0);
  const [err, setErr] = useState<unknown>(null);
  // null = follow the level S reported; a number only while the user drags
  const [drag, setDrag] = useState<number | null>(null);
  const act = async (path: string, body: unknown = {}, then?: () => void) => {
    setErr(null);
    try {
      await post(path, body);
      then?.();
      home.reload();
    } catch (e) {
      setErr(e);
    }
  };
  const media = home.data?.data?.media;
  const vol: number | null = drag ?? media?.volume ?? null;
  const setVolume = () => {
    if (drag != null) void act("volume", { percent: drag }).then(() => setDrag(null));
  };
  return (
    <Page title={t("ctl.title")}>
      <Err e={err} />
      {has(c.s, "media") && (
        <Card title={t("ctl.media")}>
          <p className="small muted">{media?.current ? `${t("ctl.nowPlaying")}: ${media.current.title || "—"} · ${media.current.artist || media.current.app}` : t("ctl.noMedia")}</p>
          <div className="actions">
            <button className="btn" onClick={() => act("media/previous")} aria-label={t("ctl.prev")}>
              ⏮
            </button>
            <button className="btn primary" onClick={() => act("media/playPause")} aria-label={t("ctl.play")}>
              ⏯
            </button>
            <button className="btn" onClick={() => act("media/next")} aria-label={t("ctl.next")}>
              ⏭
            </button>
          </div>
          <label htmlFor="vol">{t("ctl.volume")}</label>
          <div className="actions">
            <input id="vol" type="range" min={0} max={100} value={vol ?? 0} aria-valuetext={vol == null ? t("common.unknown") : `${vol}%`} onChange={(e) => setDrag(+e.target.value)} onPointerUp={setVolume} onKeyUp={setVolume} />
            <span className="mono">{vol == null ? t("common.unknown") : `${vol}%`}</span>
          </div>
          <div className="actions">
            <button className="btn" onClick={() => act("volume", { muted: true })}>
              {t("ctl.mute")}
            </button>
            <button className="btn" onClick={() => act("volume", { muted: false })}>
              {t("ctl.unmute")}
            </button>
          </div>
        </Card>
      )}
      {has(c.s, "appLaunch") && (
        <Card title={t("ctl.apps")}>
          {(apps.data ?? []).map((a) => (
            <div key={a.id} className="row">
              <span>{a.label}</span>
              <button className="btn" onClick={() => act(`apps/${encodeURIComponent(a.id)}/plan`, {}, () => c.go("approvals"))}>
                {t("ctl.launch")}
              </button>
            </div>
          ))}
          <Err e={apps.err} />
        </Card>
      )}
      {has(c.s, "workspace") && (
        <Card title={t("ctl.workspaces")}>
          {(ws.data ?? []).map((w) => (
            <div key={w.id} className="row">
              <span>{w.name}</span>
              <button className="btn" onClick={() => act(`workspaces/${encodeURIComponent(w.id)}/plan`, {}, () => c.go("approvals"))}>
                {t("ctl.activate")}
              </button>
            </div>
          ))}
          <Err e={ws.err} />
        </Card>
      )}
      <p className="small muted">{t("ctl.power")}</p>
      {!has(c.s, "media") && !has(c.s, "appLaunch") && !has(c.s, "workspace") && <NoScope />}
    </Page>
  );
}

function Focus({ c }: { c: Ctx }) {
  const h = useLoad<J>(has(c.s, "focusRead") ? "focus" : null, c.tick);
  const [err, setErr] = useState<unknown>(null);
  if (!has(c.s, "focusRead")) return <Page title={t("focus.title")} back={() => c.go("more")}><NoScope /></Page>;
  const act = async (path: string, body: unknown = {}) => {
    setErr(null);
    try {
      await post(path, body);
      h.reload();
    } catch (e) {
      setErr(e);
    }
  };
  const f = h.data;
  const active = f && ["running", "paused", "break"].includes(f.state);
  return (
    <Page title={t("focus.title")} back={() => c.go("more")}>
      <Err e={h.err ?? err} retry={h.reload} />
      <Stale at={h.at} stream={c.stream} />
      {f && (
        <Card>
          <FocusLine f={f} />
        </Card>
      )}
      {has(c.s, "focusControl") && f && (
        <div className="actions wrap">
          {!active &&
            [25, 50, 90].map((m) => (
              <button key={m} className="btn" onClick={() => act("focus/start", { minutes: m })}>
                {t("focus.start")} · {t("focus.minutes", { n: m })}
              </button>
            ))}
          {active && f.ticking && (
            <button className="btn" onClick={() => act("focus/pause")}>
              {t("focus.pause")}
            </button>
          )}
          {active && !f.ticking && (
            <button className="btn" onClick={() => act("focus/resume")}>
              {t("focus.resume")}
            </button>
          )}
          {active && (
            <button className="btn primary" onClick={() => act("focus/complete")}>
              {t("focus.complete")}
            </button>
          )}
        </div>
      )}
    </Page>
  );
}

function Projects({ c, id }: { c: Ctx; id?: string }) {
  const list = useLoad<J[]>(has(c.s, "projectRead") && !id ? "projects" : null, c.tick);
  const one = useLoad<J>(has(c.s, "projectRead") && id ? `projects/${encodeURIComponent(id)}` : null, c.tick);
  if (!has(c.s, "projectRead")) return <Page title={t("proj.title")} back={() => c.go("more")}><NoScope /></Page>;
  if (id) {
    const p = one.data;
    const g = p?.git;
    return (
      <Page title={p?.name ?? t("proj.title")} back={() => c.go("projects")}>
        <Err e={one.err} retry={one.reload} />
        {p && (
          <>
            {p.description && <p>{p.description}</p>}
            <Card title={t("proj.git")}>
              {g ? (
                <>
                  <Row k={t("proj.branch")} v={g.branch ?? "—"} />
                  <Row k="" v={t("proj.changes", { n: (g.staged ?? 0) + (g.unstaged ?? 0) + (g.untracked ?? 0) })} />
                  {g.ahead != null && <Row k="" v={`${t("proj.ahead", { n: g.ahead })} · ${t("proj.behind", { n: g.behind ?? 0 })}`} />}
                  {g.commitSubject && <p className="small muted">{g.commitSubject}</p>}
                </>
              ) : (
                <p className="muted">{t("proj.noGit")}</p>
              )}
            </Card>
          </>
        )}
      </Page>
    );
  }
  return (
    <Page title={t("proj.title")} back={() => c.go("more")}>
      <Err e={list.err} retry={list.reload} />
      {list.data && !list.data.length && <p className="muted">{t("common.none")}</p>}
      {(list.data ?? []).map((p) => (
        <Card key={p.id} onClick={() => c.go(`projects/${p.id}`)}>
          <div className="row">
            <strong>{p.name}</strong>
            <span className="small muted">{(p.techs ?? []).slice(0, 3).join(" · ")}</span>
          </div>
        </Card>
      ))}
    </Page>
  );
}

function Automations({ c }: { c: Ctx }) {
  const h = useLoad<J[]>(has(c.s, "automation") ? "automations" : null, c.tick);
  const [dry, setDry] = useState<Record<string, J>>({});
  const [err, setErr] = useState<unknown>(null);
  if (!has(c.s, "automation")) return <Page title={t("auto.title")} back={() => c.go("more")}><NoScope /></Page>;
  const run = async (path: string, id?: string) => {
    setErr(null);
    try {
      const r = await post<J>(path, {});
      if (id) setDry((d) => ({ ...d, [id]: r }));
      else c.go("approvals");
    } catch (e) {
      setErr(e);
    }
  };
  return (
    <Page title={t("auto.title")} back={() => c.go("more")}>
      <Err e={h.err ?? err} retry={h.reload} />
      {h.data && !h.data.length && <p className="muted">{t("common.none")}</p>}
      {(h.data ?? []).map((w) => (
        <Card key={w.id} title={w.name} aside={<span className="small muted">{w.valid ? t("auto.valid") : t("auto.invalid")}</span>}>
          {dry[w.id] && <p className="small">{t("auto.dryResult", { n: dry[w.id].steps, r: dry[w.id].maxRisk })}</p>}
          <div className="actions">
            <button className="btn" onClick={() => run(`automations/${encodeURIComponent(w.id)}/dry-run`, w.id)}>
              {t("auto.dry")}
            </button>
            <button className="btn" disabled={!w.valid} onClick={() => run(`automations/${encodeURIComponent(w.id)}/plan`)}>
              {t("auto.run")}
            </button>
          </div>
        </Card>
      ))}
    </Page>
  );
}

function Knowledge({ c }: { c: Ctx }) {
  const [q, setQ] = useState("");
  const [r, setR] = useState<J | null>(null);
  const [err, setErr] = useState<unknown>(null);
  if (!has(c.s, "knowledge")) return <Page title={t("kn.title")} back={() => c.go("more")}><NoScope /></Page>;
  const search = async () => {
    setErr(null);
    try {
      setR(await get<J>(`knowledge/search?q=${encodeURIComponent(q.trim())}`));
    } catch (e) {
      setErr(e);
    }
  };
  return (
    <Page title={t("kn.title")} back={() => c.go("more")}>
      <p className="small muted">{t("kn.note")}</p>
      <form
        className="composer"
        onSubmit={(e) => {
          e.preventDefault();
          void search();
        }}
      >
        <input type="search" maxLength={200} value={q} placeholder={t("kn.ph")} onChange={(e) => setQ(e.target.value)} aria-label={t("kn.ph")} />
      </form>
      <Err e={err} />
      {r && !r.hits?.length && <p className="muted" role="status">{t("kn.empty")}</p>}
      {(r?.hits ?? []).map((h: J, i: number) => (
        <Card key={i} title={h.title}>
          <p className="small">
            {(h.snippet ?? []).map((s: J, j: number) => (s.h ? <mark key={j}>{s.t}</mark> : <span key={j}>{s.t}</span>))}
          </p>
        </Card>
      ))}
    </Page>
  );
}

function Notifications({ c }: { c: Ctx }) {
  const h = useLoad<{ notifications: J[] }>(has(c.s, "notificationsRead") ? "notifications" : null, c.tick);
  if (!has(c.s, "notificationsRead")) return <Page title={t("notes.title")} back={() => c.go("more")}><NoScope /></Page>;
  return (
    <Page title={t("notes.title")} back={() => c.go("more")}>
      <Err e={h.err} retry={h.reload} />
      {h.data && !h.data.notifications.length && <p className="muted">{t("notes.empty")}</p>}
      <Card>{(h.data?.notifications ?? []).map((n) => <NoteRow key={n.seq} n={n} />)}</Card>
    </Page>
  );
}

function Settings({ c, out }: { c: Ctx; out: () => void }) {
  const [theme, setTheme] = useState(pref(PREF_THEME) ?? "auto");
  const [lang, setL] = useState(getLang());
  const [err, setErr] = useState<unknown>(null);
  const logout = async (forget: boolean) => {
    if (forget && !confirm(t("set.forgetConfirm"))) return;
    try {
      await post(forget ? "session/forget" : "session/logout", {});
      out();
    } catch (e) {
      setErr(e);
    }
  };
  return (
    <Page title={t("set.title")} back={() => c.go("more")}>
      <Card title={t("set.device")}>
        <p>{c.s.device.name}</p>
      </Card>
      <Card title={t("set.scopes")}>
        <ul className="scopes">
          {c.s.scopes.map((s) => (
            <li key={s}>{t(`scope.${s}`)}</li>
          ))}
        </ul>
      </Card>
      <Card title={t("set.lang")}>
        <div className="actions">
          {(["tr", "en"] as Lang[]).map((l) => (
            <button
              key={l}
              className={`btn ${lang === l ? "primary" : ""}`}
              onClick={() => {
                setLang(l);
                setPref(PREF_LANG, l);
                setL(l);
                c.refresh();
              }}
            >
              {l === "tr" ? "Türkçe" : <span lang="en">English</span>}
            </button>
          ))}
        </div>
      </Card>
      <Card title={t("set.theme")}>
        <div className="actions">
          {["auto", "dark", "light"].map((v) => (
            <button
              key={v}
              className={`btn ${theme === v ? "primary" : ""}`}
              onClick={() => {
                setTheme(v);
                setPref(PREF_THEME, v);
                applyTheme(v);
              }}
            >
              {t(`set.theme${v[0].toUpperCase()}${v.slice(1)}`)}
            </button>
          ))}
        </div>
      </Card>
      <p className="small muted">{t("set.about")}</p>
      <Err e={err} />
      <div className="actions wrap">
        <button className="btn" onClick={() => logout(false)}>
          {t("set.logout")}
        </button>
        <button className="btn danger" onClick={() => logout(true)}>
          {t("set.forget")}
        </button>
      </div>
    </Page>
  );
}

function More({ c }: { c: Ctx }) {
  const items: [string, string][] = [
    ["approvals", "appr.title"],
    ["system", "sys.title"],
    ["focus", "focus.title"],
    ["projects", "proj.title"],
    ["automations", "auto.title"],
    ["knowledge", "kn.title"],
    ["notifications", "notes.title"],
    ["settings", "set.title"],
  ];
  return (
    <Page title={t("more.title")}>
      <nav className="list">
        {items.map(([r, k]) => (
          <button key={r} className="card card-btn" onClick={() => c.go(r)}>
            {t(k)}
          </button>
        ))}
      </nav>
    </Page>
  );
}

// ── app shell ──
function App() {
  const [auth, setAuth] = useState<"loading" | "ok" | "pair" | "offline" | AuthState>(PAIR ? "pair" : "loading");
  const [s, setS] = useState<Session | null>(null);
  const [route, go] = useRoute();
  const [tick, setTick] = useState(0);
  const [stream, setStream] = useState<StreamState>("connecting");
  const [sys, setSys] = useState<J | null>(null);
  const [toastMsg, setToast] = useState<string | null>(null);
  const [, force] = useState(0);
  const loadSession = useCallback(async () => {
    try {
      setS(await get<Session>("session"));
      setAuth("ok");
    } catch (e) {
      // not an answer about this phone's access: keep the pairing, offer a retry (a known session stays as it is)
      if (!(e instanceof ApiError && e.status === 401)) setAuth((a) => (a === "ok" ? a : "offline"));
    }
  }, []);
  useEffect(() => {
    setAuthHandler((a) => {
      setS(null);
      setAuth(a);
    });
    if (!PAIR) void loadSession();
  }, [loadSession]);
  // live events only while the page is visible (no background polling)
  useEffect(() => {
    if (auth !== "ok" || !s) return;
    let close: (() => void) | null = null;
    const start = () => {
      close?.();
      close = openStream(
        has(s, "systemRead") ? ["system"] : [],
        (e) => {
          if (e.kind === "system") setSys(e.data);
          else if (e.kind === "session") void loadSession();
          else setTick((x) => x + 1);
        },
        setStream,
      );
    };
    const vis = () => {
      if (document.visibilityState === "visible") {
        start();
        setTick((x) => x + 1);
      } else {
        close?.();
        close = null;
        setStream("offline");
      }
    };
    start();
    document.addEventListener("visibilitychange", vis);
    return () => {
      document.removeEventListener("visibilitychange", vis);
      close?.();
    };
  }, [auth, s, loadSession]);
  useEffect(() => {
    if (!toastMsg) return;
    const id = setTimeout(() => setToast(null), 2500);
    return () => clearTimeout(id);
  }, [toastMsg]);
  if (auth === "loading") return <main className="page center muted">{t("common.loading")}</main>;
  if (auth === "offline") {
    return (
      <main className="page pair">
        <img className="brand" src="/icon-192.png" alt="" width={64} height={64} />
        <h1>S Remote</h1>
        <p className="note" role="alert">{t("err.offline")}</p>
        <button className="btn primary" onClick={() => void loadSession()}>{t("conn.retry")}</button>
      </main>
    );
  }
  if (auth !== "ok" || !s) {
    return (
      <Pairing
        secret={auth === "pair" ? PAIR : null}
        auth={auth === "pair" || auth === "ok" ? null : auth}
        onPaired={() => {
          go("home");
          void loadSession();
        }}
      />
    );
  }
  const c: Ctx = { s, tick, stream, go, sys, refresh: () => force((x) => x + 1), toast: setToast };
  const [a, b, d] = route;
  let view: React.ReactNode;
  switch (a) {
    case "system": view = <System c={c} />; break;
    case "ai": view = b === "new" ? <AiNew c={c} /> : b ? <AiTask c={c} id={b} /> : <AiList c={c} />; break;
    case "approvals": view = <Approvals c={c} />; break;
    case "assistant": view = <Assistant c={c} />; break;
    case "controls": view = <Controls c={c} />; break;
    case "focus": view = <Focus c={c} />; break;
    case "projects": view = <Projects c={c} id={b} />; break;
    case "automations": view = <Automations c={c} />; break;
    case "knowledge": view = <Knowledge c={c} />; break;
    case "notifications": view = <Notifications c={c} />; break;
    case "settings": view = <Settings c={c} out={() => { setS(null); setAuth("required"); }} />; break;
    case "more": view = <More c={c} />; break;
    default: view = <Home c={c} />;
  }
  void d;
  const tabs: [string, string][] = [
    ["home", "nav.home"],
    ["ai", "nav.ai"],
    ["assistant", "nav.assistant"],
    ["controls", "nav.controls"],
    ["more", "nav.more"],
  ];
  return (
    <>
      <div className={`conn ${stream}`} role="status">
        <span className="dot" aria-hidden="true" />
        {t(`conn.${stream}`)}
      </div>
      {view}
      {toastMsg && (
        <div className="toast" role="status">
          {toastMsg}
        </div>
      )}
      <nav className="tabs" aria-label="S Remote">
        {tabs.map(([r, k]) => (
          <button key={r} className={a === r || (r === "more" && !tabs.some(([x]) => x === a)) ? "on" : ""} onClick={() => go(r)} aria-current={a === r ? "page" : undefined}>
            {t(k)}
          </button>
        ))}
      </nav>
    </>
  );
}

createRoot(document.getElementById("app")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

if ("serviceWorker" in navigator && location.protocol === "https:") {
  navigator.serviceWorker.register("/sw.js", { scope: "/" }).catch(() => {});
}
