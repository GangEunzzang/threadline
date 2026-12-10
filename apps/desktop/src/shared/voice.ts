import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import type { Lang } from "./i18n";

export type VoiceLang = "auto" | "en" | "ko";
export type VoicePrefs = { lang: VoiceLang; sendOnRelease: boolean };

const KEY = "threadline.voice";
const DEFAULTS: VoicePrefs = { lang: "auto", sendOnRelease: false };

function load(): VoicePrefs {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<VoicePrefs>;
    return {
      lang: raw.lang === "en" || raw.lang === "ko" ? raw.lang : "auto",
      sendOnRelease: raw.sendOnRelease === true,
    };
  } catch {
    return DEFAULTS;
  }
}

export const useVoicePrefs = create<VoicePrefs & { set: (p: Partial<VoicePrefs>) => void }>((set, get) => ({
  ...load(),
  set: (p) => {
    const next = { lang: get().lang, sendOnRelease: get().sendOnRelease, ...p };
    try {
      localStorage.setItem(KEY, JSON.stringify(next));
    } catch {
      /* the choice still holds for this session */
    }
    set(next);
  },
}));

/** Auto dictates in the language the app is shown in. */
export function dictationLang(pref: VoiceLang, app: Lang): Lang {
  return pref === "auto" ? app : pref;
}

/** A press shorter than this keeps listening until the next press; a longer one stops when let go. */
export const HOLD_MS = 350;

export function afterRelease(heldMs: number): "keep" | "stop" {
  return heldMs < HOLD_MS ? "keep" : "stop";
}

/** Dictation shortcut: ⌥Space, held to talk or tapped to start and stop. */
export function isVoiceKey(e: { key: string; code?: string; altKey: boolean; metaKey: boolean; ctrlKey: boolean; shiftKey: boolean }): boolean {
  return e.altKey && !e.metaKey && !e.ctrlKey && !e.shiftKey && (e.code === "Space" || e.key === " ");
}

/** Joins dictated words onto the text around the caret with one space between. */
export function spliceDictation(before: string, words: string, after: string): { text: string; caret: number } {
  const w = words.trim();
  if (!w) return { text: before + after, caret: before.length };
  const lead = before && !/\s$/.test(before) ? " " : "";
  const trail = after && !/^\s/.test(after) ? " " : "";
  const head = before + lead + w;
  return { text: head + trail + after, caret: head.length };
}

export type VoiceEvent =
  | { event: "ready" | "preparing" | "cancelled"; session: number }
  | { event: "level"; value: number; session: number }
  | { event: "partial" | "final"; text: string; session: number }
  | { event: "error"; code: string; message?: string; session: number };

export type VoiceStatus = { available: boolean; mic?: "authorized" | "denied" | "restricted" | "not_determined" | null };

export const voice = {
  status: () => invoke<VoiceStatus>("voice_status"),
  start: (lang: Lang) => invoke<number>("voice_start", { lang }),
  stop: () => invoke<void>("voice_stop"),
  cancel: () => invoke<void>("voice_cancel"),
  listen: (fn: (e: VoiceEvent) => void) => listen<VoiceEvent>("voice://event", (e) => fn(e.payload)),
};

export const PRIVACY_MIC = "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";
export const PRIVACY_SPEECH = "x-apple.systempreferences:com.apple.preference.security?Privacy_SpeechRecognition";
