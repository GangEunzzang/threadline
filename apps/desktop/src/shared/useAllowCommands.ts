import { useState } from "react";
import { ALLOW_COMMANDS_KEY, syncCompanion } from "./companionSync";

export function useAllowCommands(): [boolean, (value: boolean) => void] {
  const [value, setValue] = useState(() => localStorage.getItem(ALLOW_COMMANDS_KEY) !== "false");
  const set = (next: boolean) => {
    localStorage.setItem(ALLOW_COMMANDS_KEY, String(next));
    setValue(next);
    syncCompanion();
  };
  return [value, set];
}
