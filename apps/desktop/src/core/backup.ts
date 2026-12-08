// Phase 21 — S Backup status shared by Home and the Backup Center. Loaded once when a surface asks and again when the
// engine reports a change (`backup://changed` carries no data). Nothing polls.
import { listen } from "@tauri-apps/api/event";
import { commands, type BackupStatus_Serialize as Status } from "../ipc/bindings";

let status: Status | null = null; let started = false; let seq = 0;
const subs = new Set<(s: Status | null) => void>();
export const backupStatus = () => status;
export async function refreshBackup() {
  const my = ++seq;
  const s = await commands.backupGetStatus().catch(() => null);
  if (my === seq) { status = s; subs.forEach((f) => f(s)); }
  return s;
}
export function onBackup(f: (s: Status | null) => void) {
  subs.add(f);
  if (!started) { started = true; void listen("backup://changed", () => { if (subs.size) void refreshBackup(); }).catch(() => {}); }
  void refreshBackup();
  return () => { subs.delete(f); };
}
