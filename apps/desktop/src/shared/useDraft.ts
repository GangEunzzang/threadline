import { useCallback, useState } from "react";

const PREFIX = "threadline.draft.";

const read = (key: string) => localStorage.getItem(PREFIX + key) ?? "";

export function useDraft(key: string): [string, (value: string) => void, () => void] {
  const [state, setState] = useState(() => ({ key, value: read(key) }));
  if (state.key !== key) setState({ key, value: read(key) });

  const update = useCallback(
    (next: string) => {
      setState({ key, value: next });
      if (next) localStorage.setItem(PREFIX + key, next);
      else localStorage.removeItem(PREFIX + key);
    },
    [key],
  );
  const clear = useCallback(() => update(""), [update]);
  return [state.key === key ? state.value : read(key), update, clear];
}
