import { createStore, type StoreApi } from "zustand/vanilla";

/** How far one design has come together: the layers that are on the page of those that have been written. `ended` once the file reads as finished, `whole` once the run is over. */
export type Progress = { shown: number; total: number; names: string[]; depths: number[]; ended: boolean; whole: boolean; done: boolean };
export type ProgressStore = StoreApi<Progress>;

export const newProgress = (): ProgressStore => createStore<Progress>(() => ({ shown: 0, total: 0, names: [], depths: [], ended: false, whole: false, done: false }));

/** One store per option of a round, made the first time it is asked for. */
export class ProgressStores {
  private byKey = new Map<string, ProgressStore>();

  constructor(readonly round: number) {}

  of(key: string): ProgressStore {
    let store = this.byKey.get(key);
    if (!store) {
      store = newProgress();
      this.byKey.set(key, store);
    }
    return store;
  }
}
