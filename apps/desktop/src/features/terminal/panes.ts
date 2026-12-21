const writers = new Map<string, (data: string) => void>();
const waiting = new Map<string, string>();

/** A pane is ready for typing; anything sent to it before now goes in first. */
export function register(pane: string, write: (data: string) => void): () => void {
  writers.set(pane, write);
  const early = waiting.get(pane);
  if (early) {
    waiting.delete(pane);
    write(early);
  }
  return () => {
    if (writers.get(pane) === write) writers.delete(pane);
  };
}

/** Types into a pane, now or as soon as its shell has started. */
export function typeInto(pane: string, data: string) {
  const write = writers.get(pane);
  if (write) write(data);
  else waiting.set(pane, (waiting.get(pane) ?? "") + data);
}

export function forget(pane: string) {
  waiting.delete(pane);
}
