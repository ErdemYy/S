// Phase 19 — one voice entry for Home, AI Center and Automation. It uses the existing S Voice engine exactly like the
// S Command "Speak" entry: open the Assistant and start a push-to-talk session (`voice_start("button")`). No new
// microphone path, no new speech engine. When voice is off or unavailable, the Voice settings open instead.
// What is said becomes an Assistant message; anything with side effects still needs its own on-screen approval —
// voice can never approve a high-risk action (ADR-0026).
import "../core/i18n-uni";
import { commands } from "../ipc/bindings";
import { router } from "../core/router";
import { t } from "../core/i18n";
import { esc } from "../core/dom";
import { isNative } from "../platform/native";
import { toast } from "./ui";
import "../styles/center.css";

export function askByVoice() {
  router.go("#/assistant");
  void commands.voiceStart("button").catch(() => { toast(t("uni.voice.off")); router.go("#/settings/voice"); });
}

/** A small button; empty in the browser prototype (no Voice engine there). */
export const voiceButton = (cls = "btn btn--sm") => (isNative
  ? `<button type="button" class="${cls} uni-voice" data-voice title="${esc(t("uni.voice.d"))}"><svg class="i" aria-hidden="true"><use href="#i-mic"/></svg><span>${esc(t("uni.voice.ask"))}</span></button>`
  : "");

/** Delegated click handler for any `[data-voice]` inside `root`; returns the remover. */
export function bindVoice(root: HTMLElement): () => void {
  const on = (e: Event) => { if ((e.target as Element).closest("[data-voice]")) { e.preventDefault(); askByVoice(); } };
  root.addEventListener("click", on);
  return () => root.removeEventListener("click", on);
}
