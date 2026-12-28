import type { MapView } from "@threadline/api-client";

export type PhotosAsk = "offer" | "going" | "sign_in" | "failed" | "done";

/** What the strip above the map says about photos of the real pages, if anything. */
export function photosAsk(view: Pick<MapView, "photos" | "can_photo" | "screens">): PhotosAsk | null {
  const phase = view.photos?.phase;
  if (phase === "starting" || phase === "taking") return "going";
  if (phase) return phase;
  const pictured = view.screens.some((s) => s.photo !== null || s.latest?.cover);
  return view.can_photo && view.screens.length > 0 && !pictured ? "offer" : null;
}
