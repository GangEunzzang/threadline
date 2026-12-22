import { useMemo } from "react";
import { DocMarkdown, type DocContext } from "./DocMarkdown";

/** Markdown that isn't a doc of the repository, such as a comment, drawn the way docs are: links, lists, code and tables. */
export function MarkdownView({ repo, source }: { repo: string; source: string }) {
  const ctx = useMemo<DocContext>(() => ({ repo, path: "", openDoc: () => undefined, scrollTo: () => undefined }), [repo]);
  return <DocMarkdown source={source} ctx={ctx} />;
}
