import { useState } from "react";

const KEY = "threadline.allowCommands";

export function useAllowCommands(): [boolean, (value: boolean) => void] {
  const [value, setValue] = useState(() => localStorage.getItem(KEY) !== "false");
  const set = (next: boolean) => {
    localStorage.setItem(KEY, String(next));
    setValue(next);
  };
  return [value, set];
}
