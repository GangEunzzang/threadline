import type { AgentSpec } from "@threadline/api-client";

/** Splits arguments the way a shell would for plain words and quotes; no variables or escapes beyond `\"`. */
export function splitArgs(line: string): string[] {
  const out: string[] = [];
  let cur = "";
  let quote: '"' | "'" | null = null;
  let has = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i] as string;
    if (quote) {
      if (c === quote) quote = null;
      else if (c === "\\" && quote === '"' && line[i + 1] === '"') cur += line[++i];
      else cur += c;
    } else if (c === '"' || c === "'") {
      quote = c;
      has = true;
    } else if (/\s/.test(c)) {
      if (has || cur) out.push(cur);
      cur = "";
      has = false;
    } else cur += c;
  }
  if (has || cur) out.push(cur);
  return out;
}

export function joinArgs(args: string[] | undefined): string {
  return (args ?? []).map((a) => (a === "" || /[\s"']/.test(a) ? `"${a.replace(/"/g, '\\"')}"` : a)).join(" ");
}

export function idFrom(label: string): string {
  return label.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 32);
}

export type FormState = {
  label: string;
  id: string;
  command: string;
  args: string;
  prompt: AgentSpec["prompt"];
  output: AgentSpec["output"];
  doneMarker: string;
  autoApprove: string;
  readOnly: string;
  resume: string;
  model: string;
  models: string;
};

export function formOf(spec: AgentSpec | null): FormState {
  return {
    label: spec?.label ?? "",
    id: spec?.id ?? "",
    command: spec?.command ?? "",
    args: spec ? joinArgs(spec.args) : "{prompt}",
    prompt: spec?.prompt ?? "argument",
    output: spec?.output ?? "text",
    doneMarker: spec?.done_marker ?? "",
    autoApprove: joinArgs(spec?.auto_approve),
    readOnly: joinArgs(spec?.read_only),
    resume: joinArgs(spec?.resume),
    model: joinArgs(spec?.model),
    models: joinArgs(spec?.models),
  };
}

export function specOf(f: FormState, base: AgentSpec | null): AgentSpec {
  return {
    ...(base ?? { version_args: ["--version"], install: {} }),
    id: f.id.trim() || idFrom(f.label),
    label: f.label.trim(),
    command: f.command.trim(),
    args: splitArgs(f.args),
    prompt: f.prompt,
    output: f.output,
    auto_approve: splitArgs(f.autoApprove),
    read_only: splitArgs(f.readOnly),
    resume: splitArgs(f.resume),
    model: splitArgs(f.model),
    models: splitArgs(f.models),
    done_marker: f.doneMarker.trim() || undefined,
  };
}
