export type SaveState = "idle" | "pending" | "saving" | "saved" | "failed";

/**
 * Saves a value a moment after it last changed, one save at a time, and again when it changed while saving.
 * `flush` saves what is waiting right away and says whether everything is saved.
 */
export class Autosaver<T> {
  state: SaveState = "idle";
  error: string | null = null;
  private saved: string;
  private next: T;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private running: Promise<boolean> | null = null;
  private listeners = new Set<() => void>();

  constructor(
    initial: T,
    private save: (value: T) => Promise<unknown>,
    private delay = 600,
  ) {
    this.saved = JSON.stringify(initial);
    this.next = initial;
  }

  get dirty(): boolean {
    return JSON.stringify(this.next) !== this.saved;
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  set(value: T): void {
    this.next = value;
    clearTimeout(this.timer);
    if (!this.dirty) {
      if (this.state === "pending" || this.state === "failed") this.emit("saved");
      return;
    }
    if (!this.running) this.emit("pending");
    this.timer = setTimeout(() => void this.flush(), this.delay);
  }

  async flush(force = false): Promise<boolean> {
    clearTimeout(this.timer);
    while (this.running) await this.running;
    if (!this.dirty && !force) return true;
    const value = this.next;
    const key = JSON.stringify(value);
    this.emit("saving");
    this.running = this.save(value).then(
      () => {
        this.saved = key;
        return true;
      },
      (e: unknown) => {
        this.error = e instanceof Error ? e.message : String(e);
        return false;
      },
    );
    const ok = await this.running;
    this.running = null;
    if (!ok) {
      this.emit("failed");
      return false;
    }
    if (this.dirty) return this.flush();
    this.emit("saved");
    return true;
  }

  private emit(state: SaveState): void {
    this.state = state;
    if (state !== "failed") this.error = null;
    for (const l of this.listeners) l();
  }
}
