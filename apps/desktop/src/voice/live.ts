// Phase 16 — main-window voice client. One listener per event for the whole window; screens subscribe. The voice
// service (Rust) owns every decision: this module only mirrors its status, forwards the level to whoever draws the
// waveform and hands final transcripts to the Assistant (the single consumer).
import { listen } from "@tauri-apps/api/event";
import { commands, type VoiceStatus_Serialize as Status, type VoiceTranscript_Serialize } from "../ipc/bindings";
import { isNative } from "../platform/native";

/** `voice://level` payload (s-voice `Level`) — real samples of the open microphone, nothing decorative. */
export type VoiceLevel = { session: number; db: number; wave: number[]; speech: boolean };
/** `voice://partial` payload: provisional text while the user still speaks (shown only, never sent). */
export type VoicePartial = { session: number; text: string };
/** A final transcript (s-voice `Transcript`), taken once with `voice_take_transcript`. */
export type VoiceTranscript = VoiceTranscript_Serialize;
/** `voice://install` payload. */
export type VoiceInstallEvent = { id: string; progress: { item: string; file: number; files: number; done: number | null; total: number | null; stage: string } | null; done: string | null };

let status: Status | null = null;
const statusSubs = new Set<(s: Status) => void>();
const levelSubs = new Set<(l: VoiceLevel) => void>();
const partialSubs = new Set<(p: VoicePartial) => void>();
const installSubs = new Set<(e: VoiceInstallEvent) => void>();
let onTranscript: ((t: VoiceTranscript) => void) | null = null;
let started = false;

function start() {
  if (started || !isNative) return;
  started = true;
  void listen<Status>("voice://status", ({ payload }) => { status = payload; statusSubs.forEach((f) => f(payload)); });
  void listen<VoiceLevel>("voice://level", ({ payload }) => levelSubs.forEach((f) => f(payload)));
  void listen<VoicePartial>("voice://partial", ({ payload }) => partialSubs.forEach((f) => f(payload)));
  void listen<VoiceInstallEvent>("voice://install", ({ payload }) => installSubs.forEach((f) => f(payload)));
  // the event only says "a transcript is waiting"; the text stays in Rust memory until the Assistant takes it
  void listen<number>("voice://transcript", () => { if (onTranscript) take(); });
  void commands.voiceGetStatus().then((v) => { status = v.status; statusSubs.forEach((f) => f(v.status)); }, () => {});
}

export function voiceStatus() { start(); return status; }
export function onVoiceStatus(f: (s: Status) => void) { start(); statusSubs.add(f); if (status) f(status); return () => { statusSubs.delete(f); }; }
export function onVoiceLevel(f: (l: VoiceLevel) => void) { start(); levelSubs.add(f); return () => { levelSubs.delete(f); }; }
export function onVoicePartial(f: (p: VoicePartial) => void) { start(); partialSubs.add(f); return () => { partialSubs.delete(f); }; }
export function onVoiceInstall(f: (e: VoiceInstallEvent) => void) { start(); installSubs.add(f); return () => { installSubs.delete(f); }; }
function take() { void commands.voiceTakeTranscript().then((tr) => { if (tr && onTranscript) onTranscript(tr); }, () => {}); }
/** The Assistant registers here; a transcript that is already waiting (shortcut from another screen) is taken once. */
export function takeTranscripts(f: (t: VoiceTranscript) => void) {
  start(); onTranscript = f; take();
  return () => { if (onTranscript === f) onTranscript = null; };
}

/** Busy = a session runs (another one cannot start). Mirrors `VoiceState::busy`. */
export function busy(s: Status | null) {
  return !!s && !["disabled", "ready", "waitingForWakeWord", "completed", "cancelled", "error"].includes(s.state);
}

/** Plain text for speech: no code blocks, links read as their text, markdown marks removed. */
export function speakable(md: string) {
  return md.replace(/```[\s\S]*?```/g, " ").replace(/`([^`]*)`/g, "$1").replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/^[#>\-*+\s]+/gm, "").replace(/[*_~|]/g, "").replace(/\s+/g, " ").trim().slice(0, 8000);
}
