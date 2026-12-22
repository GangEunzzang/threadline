import { useLayoutEffect, useRef, type HTMLAttributes } from "react";

/** A box whose position comes from CSS variables (`--note-left` and so on), set on the element itself. */
export function Placed({ vars, ...rest }: { vars: Record<string, string> } & HTMLAttributes<HTMLDivElement>) {
  const ref = useRef<HTMLDivElement>(null);
  const packed = JSON.stringify(vars);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    for (const [name, value] of Object.entries(JSON.parse(packed) as Record<string, string>)) el.style.setProperty(`--note-${name}`, value);
  }, [packed]);
  return <div ref={ref} {...rest} />;
}
