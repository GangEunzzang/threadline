import type { EnvKind, Environment } from "@threadline/api-client";

/** A new environment fills the first missing kind; once all three exist it adds another staging. Its name never repeats one in use. */
export function nextEnvironment(list: Environment[]): Environment {
  const has = (k: EnvKind) => list.some((e) => e.kind === k);
  const kind: EnvKind = !has("staging") ? "staging" : !has("production") ? "production" : !has("preview") ? "preview" : "staging";
  let name: string = kind;
  for (let n = 2; list.some((e) => e.name === name); n++) name = `${kind}-${n}`;
  return { name, kind, deploy: "", url: "" };
}
