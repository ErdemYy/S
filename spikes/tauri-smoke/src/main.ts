import { invoke } from "@tauri-apps/api/core";

type SmokePong = {
  message: string;
  tauriVersion: string;
  targetOs: string;
  targetArch: string;
};

const out = document.querySelector<HTMLPreElement>("#out");

async function run(): Promise<void> {
  const t0 = performance.now();
  const result: Record<string, unknown> = {};
  try {
    const pong = await invoke<SmokePong>("smoke_ping", { name: "Phase 00" });
    result.positive = { ok: true, pong };
  } catch (err) {
    result.positive = { ok: false, err };
  }
  // Negative path: the native side must reject invalid input.
  try {
    await invoke("smoke_ping", { name: "" });
    result.negative = { ok: false, note: "empty input accepted" };
  } catch (err) {
    result.negative = { ok: true, rejectedWith: err };
  }
  result.ipcRoundTripsMs = Math.round((performance.now() - t0) * 10) / 10;
  result.domContentLoadedMs = Math.round(performance.now());
  const text = JSON.stringify(result, null, 2);
  if (out) out.textContent = text;
  await invoke("smoke_report", { report: text }).catch(() => undefined);
}

window.addEventListener("DOMContentLoaded", () => void run());
