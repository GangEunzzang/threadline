import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Autosaver } from "./autosave";

type Config = { checks: string; app?: string };

describe("Autosaver", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("saves a moment after the last edit, once", async () => {
    const save = vi.fn(async () => undefined);
    const saver = new Autosaver<Config>({ checks: "npm test" }, save, 600);
    saver.set({ checks: "npm test -" });
    saver.set({ checks: "npm test --quiet" });
    expect(saver.state).toBe("pending");
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(600);
    expect(save).toHaveBeenCalledTimes(1);
    expect(save).toHaveBeenCalledWith({ checks: "npm test --quiet" });
    expect(saver.state).toBe("saved");
    expect(saver.dirty).toBe(false);
  });

  it("saves what is waiting when it is flushed, so closing loses nothing", async () => {
    const save = vi.fn(async () => undefined);
    const saver = new Autosaver<Config>({ checks: "npm test" }, save, 600);
    saver.set({ checks: "pytest" });
    await expect(saver.flush()).resolves.toBe(true);
    expect(save).toHaveBeenCalledWith({ checks: "pytest" });
    await vi.advanceTimersByTimeAsync(1000);
    expect(save).toHaveBeenCalledTimes(1);
  });

  it("doesn't save an untouched value unless told to", async () => {
    const save = vi.fn(async () => undefined);
    const saver = new Autosaver<Config>({ checks: "npm test" }, save);
    await expect(saver.flush()).resolves.toBe(true);
    expect(save).not.toHaveBeenCalled();
    expect(saver.state).toBe("idle");
    await expect(saver.flush(true)).resolves.toBe(true);
    expect(save).toHaveBeenCalledTimes(1);
    expect(saver.state).toBe("saved");
  });

  it("saves again when the value changed while a save was running", async () => {
    const seen: string[] = [];
    let release: () => void = () => undefined;
    const save = vi.fn((c: Config) => {
      seen.push(c.checks);
      return new Promise<void>((resolve) => (release = resolve));
    });
    const saver = new Autosaver<Config>({ checks: "a" }, save, 100);
    saver.set({ checks: "b" });
    await vi.advanceTimersByTimeAsync(100);
    saver.set({ checks: "c" });
    expect(saver.state).toBe("saving");
    release();
    await vi.advanceTimersByTimeAsync(0);
    release();
    await vi.advanceTimersByTimeAsync(100);
    expect(seen).toEqual(["b", "c"]);
    expect(saver.state).toBe("saved");
  });

  it("says when a save failed and stays unsaved until the value can be saved", async () => {
    const save = vi.fn(async (c: Config) => {
      if (c.app) throw new Error("There is no folder nope in this repository.");
    });
    const saver = new Autosaver<Config>({ checks: "a" }, save, 100);
    saver.set({ checks: "a", app: "nope" });
    await expect(saver.flush()).resolves.toBe(false);
    expect(saver.state).toBe("failed");
    expect(saver.error).toBe("There is no folder nope in this repository.");
    expect(saver.dirty).toBe(true);
    saver.set({ checks: "a" });
    expect(saver.state).toBe("saved");
    expect(saver.error).toBeNull();
    await expect(saver.flush()).resolves.toBe(true);
  });
});
