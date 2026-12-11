import type { TestedCode } from "@threadline/api-client";

/** `4e6671c · #215 Category keywords`, the way a run names the code it tested. */
export function testedCode(tested: TestedCode): string {
  const short = tested.commit.slice(0, 7);
  return tested.title ? `${short} · ${tested.title}` : short;
}
