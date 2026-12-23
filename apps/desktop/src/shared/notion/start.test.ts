import type { NotionConnection, NotionPlace } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { notionStart } from "./start";

const connection = (over: Partial<NotionConnection> = {}): NotionConnection => ({ state: "connected", via: "browser", workspace: "Acme", icon: null, integration: "Threadline docs", pages: 25, databases: 7, more: false, browser_ready: true, redirect: "", issue: null, ...over });
const place: NotionPlace = { id: "a", kind: "page", title: "Team handbook", url: "" };
const view = (over: Partial<Parameters<typeof notionStart>[0] & object> = {}) => ({ connection: connection(), sources: [] as NotionPlace[], syncing: false, ...over });

describe("what a connected workspace with nothing read needs", () => {
  it("asks what to read, however it was connected and however much is shared", () => {
    expect(notionStart(view())).toBe("choose");
    expect(notionStart(view({ connection: connection({ via: "token", pages: 1, databases: 0 }) }))).toBe("choose");
    expect(notionStart(view({ connection: connection({ more: true, pages: 1000 }) }))).toBe("choose");
  });

  it("does nothing while not connected, while a read runs, or once something is picked", () => {
    expect(notionStart(undefined)).toBe("none");
    expect(notionStart(view({ connection: connection({ state: "off" }) }))).toBe("none");
    expect(notionStart(view({ connection: connection({ state: "revoked" }) }))).toBe("none");
    expect(notionStart(view({ syncing: true }))).toBe("none");
    expect(notionStart(view({ sources: [place] }))).toBe("none");
  });

  it("says to share a page when nothing is shared", () => {
    expect(notionStart(view({ connection: connection({ pages: 0, databases: 0 }) }))).toBe("share");
  });
});
