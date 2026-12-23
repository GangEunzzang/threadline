import type { NotionView } from "@threadline/api-client";

/** What a connected workspace with nothing read yet needs: nothing, a choice of what to read, or pages shared first. Nothing is ever read before that choice. */
export function notionStart(view: Pick<NotionView, "connection" | "sources" | "syncing"> | undefined): "none" | "choose" | "share" {
  if (!view || view.connection.state !== "connected" || view.sources.length > 0 || view.syncing) return "none";
  const c = view.connection;
  return c.pages + c.databases === 0 ? "share" : "choose";
}
