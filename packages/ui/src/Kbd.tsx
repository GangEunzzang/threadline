import type { ReactNode } from "react";

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd
      style={{
        fontFamily: "var(--tl-font)",
        fontSize: 11,
        padding: "1px 5px",
        border: "1px solid var(--tl-line)",
        borderRadius: 4,
        color: "var(--tl-muted)",
        background: "var(--tl-sunken)",
      }}
    >
      {children}
    </kbd>
  );
}
