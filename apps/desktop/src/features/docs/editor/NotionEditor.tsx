import { call, type NotionPage, type NotionView } from "@threadline/api-client";
import { useEffect, useMemo, useState } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { docClass } from "../DocMarkdown";
import { NotionBlocks, type PageContext } from "../page/NotionBlocks";
import { headings, type Block } from "../page/notion";
import { BlockEditor, type PageRef } from "./BlockEditor";
import { latest } from "./drafts";
import type { PMNode } from "./markdown";
import { fromNotion, toNotion } from "./notionDoc";

const text: Dict<"editing"> = { en: { editing: "Editing {title}" }, ko: { editing: "{title} 편집" } };

const SEND_AFTER_MS = 900;

function Raw({ raw, ctx }: { raw: string; ctx: PageContext }) {
  const block = useMemo(() => {
    try {
      return JSON.parse(raw) as Block;
    } catch {
      return null;
    }
  }, [raw]);
  const blocks = useMemo(() => (block ? [block] : []), [block]);
  const heads = useMemo(() => headings(blocks), [blocks]);
  return <div className={docClass("page")}>{block && <NotionBlocks blocks={blocks} ctx={ctx} heads={heads} />}</div>;
}

type Sender = { changed: (doc: PMNode) => void; flush: () => Promise<void>; start: () => void; stop: () => void };

/** Hands the page to the service shortly after it stops changing; the service keeps it and sends the changed blocks to Notion. */
function sender(repo: string, path: string, first: string, sent: (view: NotionView) => void, state: (edited: boolean) => void): Sender {
  const s = { last: first, next: null as string | null, timer: 0 };
  let running: Promise<void> | null = null;
  /** Hands over until the service has the latest page; a call made while one is on its way waits for that same run. */
  const flush = (): Promise<void> => {
    window.clearTimeout(s.timer);
    running ??= (async () => {
      while (s.next !== null) {
        const sending = s.next;
        sent(await call("notion.save_page", { repo, path, blocks: JSON.parse(sending) as unknown[] }));
        s.last = sending;
        if (s.next === sending) s.next = null;
      }
      state(false);
    })().finally(() => {
      running = null;
    });
    return running;
  };
  return {
    flush,
    changed: (doc) => {
      const now = JSON.stringify(toNotion(doc));
      if (now === (s.next ?? s.last)) return;
      s.next = now === s.last ? null : now;
      window.clearTimeout(s.timer);
      state(s.next !== null);
      if (s.next !== null) s.timer = window.setTimeout(() => void flush().catch(() => undefined), SEND_AFTER_MS);
    },
    start: () => {
      if (s.next !== null) s.timer = window.setTimeout(() => void flush().catch(() => undefined), 0);
    },
    stop: () => void flush().catch(() => undefined),
  };
}

export type NotionEditorProps = {
  repo: string;
  page: NotionPage;
  ctx: PageContext;
  pages: PageRef[];
  at: { x: number; y: number } | null;
  /** The service took an edit; `view` says how its way to Notion is going. */
  onSent: (view: NotionView) => void;
  /** Whether something typed hasn't been handed to the service yet. */
  onEdited: (edited: boolean) => void;
  onDone: () => void;
};

/** A Notion page in the block editor. Edits are kept by the service at once and reach Notion as updates to the blocks that changed. */
export default function NotionEditor({ repo, page, ctx, pages, at, onSent, onEdited, onDone }: NotionEditorProps) {
  const t = useT(text);
  const [doc] = useState(() => fromNotion(page.blocks as Block[]));
  const [live] = useState(() => latest({ onSent, onEdited }));
  useEffect(() => live.set({ onSent, onEdited }));
  const [out] = useState(() => sender(repo, page.path, JSON.stringify(toNotion(doc)), (v) => live.get().onSent(v), (e) => live.get().onEdited(e)));
  useEffect(() => {
    out.start();
    return () => out.stop();
  }, [out]);
  const done = () => {
    void out.flush().catch(() => undefined).then(onDone);
  };
  return (
    <BlockEditor
      doc={doc}
      label={t("editing", { title: page.title })}
      renderRaw={(raw) => <Raw raw={raw} ctx={ctx} />}
      pages={pages}
      linkTo={(p) => p.path}
      at={at}
      notion
      onReady={() => undefined}
      onChange={out.changed}
      onEscape={done}
    />
  );
}
