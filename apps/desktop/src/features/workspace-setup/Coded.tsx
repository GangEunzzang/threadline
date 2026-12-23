import { Fragment } from "react";

/** Copy with machine values in it: what sits between backticks is shown as code, the rest as words. */
export function Coded({ children }: { children: string }) {
  return (
    <>
      {children.split("`").map((part, i) => (
        <Fragment key={i}>{i % 2 ? <code>{part}</code> : part}</Fragment>
      ))}
    </>
  );
}
