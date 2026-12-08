// S Remote — the phone's only way to S: same-origin fetch to /api/v1 with the anti-CSRF header. Credentials live in
// HttpOnly cookies set by S (never readable here, never in localStorage). Every POST carries an Idempotency-Key so a
// retried tap never runs twice. The event stream is a fetch stream (EventSource cannot send the header).

export type AuthState = "required" | "expired" | "revoked";

export class ApiError extends Error {
  constructor(public status: number, public code: string, public body: Record<string, unknown> = {}) {
    super(code);
  }
}

const BASE = "/api/v1/";

function newKey(): string {
  const b = new Uint8Array(16);
  crypto.getRandomValues(b);
  return Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
}

let onAuth: (a: AuthState) => void = () => {};
export function setAuthHandler(f: (a: AuthState) => void) {
  onAuth = f;
}

async function call<T>(method: "GET" | "POST", path: string, body?: unknown, key: string = newKey(), tries = 0): Promise<T> {
  const headers: Record<string, string> = { "X-S-Remote": "1", Accept: "application/json" };
  if (method === "POST") {
    headers["Content-Type"] = "application/json";
    headers["Idempotency-Key"] = key;
  }
  let res: Response;
  try {
    res = await fetch(BASE + path, {
      method,
      headers,
      body: method === "POST" ? JSON.stringify(body ?? {}) : undefined,
      credentials: "same-origin",
      cache: "no-store",
      referrerPolicy: "no-referrer",
    });
  } catch {
    throw new ApiError(0, "offline");
  }
  let data: Record<string, unknown> = {};
  try {
    data = await res.json();
  } catch {
    /* empty body */
  }
  // a parallel request has just renewed the session: nothing ran here, ask again with the new cookies
  if (res.status === 409 && data.error === "sessionRefresh" && tries < 4) {
    await new Promise((r) => setTimeout(r, 300 * (tries + 1)));
    return call<T>(method, path, body, key, tries + 1);
  }
  if (res.status === 401 && data.error === "auth") {
    const a = (data.auth as AuthState) ?? "required";
    onAuth(a);
    throw new ApiError(401, "auth", data);
  }
  // engine refusals carry the reason in `key`; "refused" / "unavailable" alone would say nothing
  if (!res.ok) throw new ApiError(res.status, String(data.key ?? data.error ?? "failed"), data);
  return data as T;
}

export const get = <T>(path: string) => call<T>("GET", path);
/** One user action = one key: pass the same key when the same tap is retried. */
export const post = <T>(path: string, body?: unknown, key?: string) => call<T>("POST", path, body, key);
export const idemKey = newKey;

// ── event stream ──

export type StreamState = "connecting" | "live" | "offline";
export type StreamEvent = { kind: string; data: Record<string, unknown> };

/** Reconnects with backoff while `active()` holds; reports state changes; closes on revoke / session end. */
export function openStream(
  topics: string[],
  onEvent: (e: StreamEvent) => void,
  onState: (s: StreamState) => void,
): () => void {
  let stopped = false;
  let ctl: AbortController | null = null;
  let delay = 1000;
  const run = async () => {
    while (!stopped) {
      onState("connecting");
      ctl = new AbortController();
      try {
        const res = await fetch(`${BASE}events?topics=${encodeURIComponent(topics.join(","))}`, {
          headers: { "X-S-Remote": "1", Accept: "text/event-stream" },
          credentials: "same-origin",
          cache: "no-store",
          signal: ctl.signal,
        });
        if (res.status === 401) {
          let d: Record<string, unknown> = {};
          try {
            d = await res.json();
          } catch {
            /* */
          }
          onAuth((d.auth as AuthState) ?? "required");
          return;
        }
        if (!res.ok || !res.body) throw new Error("stream");
        const reader = res.body.getReader();
        const dec = new TextDecoder();
        let buf = "";
        delay = 1000;
        for (;;) {
          const { value, done } = await reader.read();
          if (done) break;
          buf += dec.decode(value, { stream: true });
          let i: number;
          while ((i = buf.indexOf("\n\n")) >= 0) {
            const chunk = buf.slice(0, i);
            buf = buf.slice(i + 2);
            let kind = "message";
            let data = "";
            for (const line of chunk.split("\n")) {
              if (line.startsWith("event: ")) kind = line.slice(7);
              else if (line.startsWith("data: ")) data += line.slice(6);
            }
            if (chunk.startsWith(":")) continue;
            if (kind === "ready") {
              onState("live");
              continue;
            }
            let parsed: Record<string, unknown> = {};
            try {
              parsed = data ? JSON.parse(data) : {};
            } catch {
              continue;
            }
            if (kind === "revoked") {
              onAuth("revoked");
              return;
            }
            if (kind === "sessionEnded" || kind === "auth") {
              onAuth("required");
              return;
            }
            onEvent({ kind, data: parsed });
          }
        }
      } catch {
        /* network drop */
      }
      if (stopped) return;
      onState("offline");
      await new Promise((r) => setTimeout(r, delay));
      delay = Math.min(delay * 2, 30_000);
    }
  };
  void run();
  return () => {
    stopped = true;
    ctl?.abort();
  };
}
