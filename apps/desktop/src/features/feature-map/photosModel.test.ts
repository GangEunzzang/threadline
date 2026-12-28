import type { MapScreenView } from "@threadline/api-client";
import { expect, it } from "vitest";
import { photosAsk } from "./photosModel";

const screen = (photo: number | null): MapScreenView => ({ id: "home", health: "untested", changed_by: [], last_run: null, latest: null, running: null, mark: null, out_of_date: [], repair: null, photo });
const photos = { phase: "taking" as const, done: 1, total: 2, current: "Home", error: null, missed: [] };

it("offers photos only for a web app with no picture yet", () => {
  expect(photosAsk({ photos: null, can_photo: true, screens: [screen(null)] })).toBe("offer");
  expect(photosAsk({ photos: null, can_photo: true, screens: [screen(5)] })).toBeNull();
  expect(photosAsk({ photos: null, can_photo: false, screens: [screen(null)] })).toBeNull();
});

it("says how taking them goes", () => {
  expect(photosAsk({ photos, can_photo: true, screens: [screen(5)] })).toBe("going");
  expect(photosAsk({ photos: { ...photos, phase: "sign_in" }, can_photo: true, screens: [] })).toBe("sign_in");
});
