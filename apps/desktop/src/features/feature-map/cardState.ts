import type { Health, MapScreenView } from "@threadline/api-client";

export type CardTone = "ok" | "bad" | "accent" | "you" | "none";
export type CardWord = "new" | "gone" | "outOfDate" | "waiting" | Health;

/** What a map card says in a few characters: a word, or how many steps of the newest run passed. */
export type CardState = { tone: CardTone; word: CardWord; count: string | null };

const toneOf: Record<Health, CardTone> = { passing: "ok", failing: "bad", running: "accent", changing: "you", untested: "none", no_journey: "none" };

export function cardState(view: MapScreenView | undefined, waiting: boolean): CardState {
  const health = view?.health ?? "untested";
  if (view?.running) return { tone: "accent", word: "running", count: view.running.total > 0 ? `${view.running.done}/${view.running.total}` : null };
  if (view?.mark === "removed") return { tone: "bad", word: "gone", count: null };
  if (view?.mark === "new") return { tone: "accent", word: "new", count: null };
  if ((view?.out_of_date.length ?? 0) > 0) return { tone: "you", word: "outOfDate", count: null };
  if (waiting) return { tone: "none", word: "waiting", count: null };
  if (health === "no_journey") return { tone: "none", word: health, count: null };
  const latest = view?.latest;
  const count = latest && !latest.running && latest.steps > 0 ? `${latest.steps_passed}/${latest.steps}` : null;
  return { tone: toneOf[health], word: health, count };
}
