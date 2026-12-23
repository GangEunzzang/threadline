import { call, type NotionPlace, type NotionView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "../../shared/notion/Notion.module.css";

const text: Dict<
  | "newTitle" | "moveTitle" | "copyTitle" | "newHelp" | "moveHelp" | "copyHelp" | "name" | "namePlaceholder" | "where" | "repo" | "notion" | "path" | "under" | "create" | "move" | "copy" | "cancel"
  | "needNotion" | "connect" | "untitled" | "exists" | "page" | "database"
> = {
  en: {
    newTitle: "New page", moveTitle: "Move “{title}” to Notion", copyTitle: "Copy “{title}” into the repository",
    newHelp: "A Markdown doc in this repository, or a page in your Notion workspace. Either opens ready to type.",
    moveHelp: "A page with this doc’s content is made in Notion, then the file is removed from the working tree. Git still has it if it was committed.",
    copyHelp: "The page’s text is written as a Markdown file. The page in Notion stays as it is; the two are separate from then on.",
    name: "Title", namePlaceholder: "Untitled", where: "Where", repo: "Repository", notion: "Notion", path: "File", under: "Under", create: "Create", move: "Move to Notion", copy: "Copy into the repository", cancel: "Cancel",
    needNotion: "Connect Notion and pick at least one page or database first, so there is somewhere to put it.", connect: "Open Notion settings", untitled: "Untitled", exists: "{path} is already there. Pick another file name.", page: "page", database: "database",
  },
  ko: {
    newTitle: "새 문서", moveTitle: "“{title}”을(를) Notion으로 옮기기", copyTitle: "“{title}”을(를) 저장소로 복사",
    newHelp: "이 저장소의 마크다운 문서 또는 Notion 워크스페이스의 문서를 만들어요. 만들면 바로 쓸 수 있게 열려요.",
    moveHelp: "이 문서의 내용으로 Notion에 문서를 만들고, 작업 폴더에서 파일을 지워요. 커밋했다면 Git에 남아 있어요.",
    copyHelp: "문서의 글을 마크다운 파일로 써요. Notion의 문서는 그대로이고, 그 뒤로 둘은 따로예요.",
    name: "제목", namePlaceholder: "제목 없음", where: "위치", repo: "저장소", notion: "Notion", path: "파일", under: "상위", create: "만들기", move: "Notion으로 옮기기", copy: "저장소로 복사", cancel: "취소",
    needNotion: "먼저 Notion을 연결하고 문서나 데이터베이스를 하나 이상 골라 주세요. 그래야 넣을 곳이 있어요.", connect: "Notion 설정 열기", untitled: "제목 없음", exists: "{path}이(가) 이미 있어요. 다른 파일 이름을 골라 주세요.", page: "문서", database: "데이터베이스",
  },
};

export type NewPageMode = { kind: "new" } | { kind: "move"; path: string; title: string; text: string } | { kind: "copy"; title: string; text: string };

/** A file name from a title: lowercase words joined by dashes. */
export function slugOf(title: string): string {
  return title.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "").slice(0, 60) || "untitled";
}

/** A page read from Notion as a doc of the repository's own: its title and text, without where it came from. */
export function repoCopy(title: string, markdown: string): string {
  const body = markdown.replace(/^\uFEFF?---\r?\n[\s\S]*?\r?\n---[ \t]*(\r?\n|$)/, "").replace(/^\s+/, "");
  return /^#\s/.test(body) ? body : `# ${title}\n\n${body}`;
}

/** Where a new Notion page can go: under any page or database already read here. */
function parents(view: NotionView | undefined): NotionPlace[] {
  if (!view || view.connection.state !== "connected") return [];
  return [...view.docs.filter((d) => !d.parent?.startsWith("db:")).map((d) => ({ id: d.page, kind: "page" as const, title: d.title, url: d.url })), ...view.databases.map((d) => ({ id: d.id, kind: "database" as const, title: d.title, url: "" }))];
}

/** Makes a page: a new doc in the repository or in Notion, a repository doc moved to Notion, or a Notion page copied into the repository. */
export function NewPage({ repo, mode, notion, folder, known, onDone, onClose, onNotion }: { repo: string; mode: NewPageMode; notion: NotionView | undefined; /** Where the repository keeps its docs, e.g. `docs`. */ folder: string; known: Set<string>; onDone: (path: string) => void; onClose: () => void; onNotion: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const places = useMemo(() => parents(notion), [notion]);
  const [title, setTitle] = useState(mode.kind === "new" ? "" : mode.title);
  const [where, setWhere] = useState<"repo" | "notion">(mode.kind === "move" ? "notion" : "repo");
  const [file, setFile] = useState<string | null>(null);
  const [parent, setParent] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const name = title.trim() || t("untitled");
  const path = (file ?? `${folder ? `${folder}/` : ""}${slugOf(name)}.md`).trim();
  const under = places.find((p) => p.id === parent) ?? places[0];
  const toNotion = where === "notion";
  const blocked = toNotion ? !under : !path.endsWith(".md") || known.has(path);
  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      if (toNotion && under) {
        const made = await call("notion.create_page", { repo, parent: under, title: name, markdown: mode.kind === "move" ? mode.text : "" });
        if (mode.kind === "move") await call("docs.remove", { repo, path: mode.path });
        onDone(made.path);
      } else {
        const saved = await call("docs.save", { repo, path, text: mode.kind === "copy" ? repoCopy(name, mode.text) : `# ${name}\n\n` });
        if (!saved.saved) throw new Error(t("exists", { path }));
        onDone(path);
      }
      ref.current?.close();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(false);
    }
  };
  return (
    <dialog ref={ref} className={styles.dialog} onClose={(e) => e.target === e.currentTarget && onClose()} aria-labelledby={id}>
      <div className={styles.dialogHead}>
        <h2 id={id} className={styles.dialogTitle}>
          {mode.kind === "new" ? t("newTitle") : mode.kind === "move" ? t("moveTitle", { title: mode.title }) : t("copyTitle", { title: mode.title })}
        </h2>
        <p className={styles.help}>{t(mode.kind === "new" ? "newHelp" : mode.kind === "move" ? "moveHelp" : "copyHelp")}</p>
      </div>
      <form
        className={styles.dialogBody}
        onSubmit={(e) => {
          e.preventDefault();
          if (!blocked && !busy) void run();
        }}
      >
        {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
        <label className={styles.field}>
          {t("name")}
          <input className={styles.fieldInput} autoFocus value={title} placeholder={t("namePlaceholder")} onChange={(e) => setTitle(e.target.value)} />
        </label>
        {mode.kind === "new" && (
          <div className={styles.field} role="radiogroup" aria-label={t("where")}>
            {t("where")}
            <div className={styles.places}>
              {(["repo", "notion"] as const).map((w) => (
                <button key={w} type="button" role="radio" aria-checked={where === w} className={styles.place} onClick={() => setWhere(w)}>
                  {t(w)}
                </button>
              ))}
            </div>
          </div>
        )}
        {toNotion ? (
          places.length > 0 ? (
            <label className={styles.field}>
              {t("under")}
              <select className={styles.fieldInput} value={under?.id ?? ""} onChange={(e) => setParent(e.target.value)}>
                {places.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.title} · {t(p.kind)}
                  </option>
                ))}
              </select>
            </label>
          ) : (
            <Notice tone="info" action={<Button kind="ghost" onClick={onNotion}>{t("connect")}</Button>}>
              {t("needNotion")}
            </Notice>
          )
        ) : (
          <label className={styles.field}>
            {t("path")}
            <input className={styles.fieldInput} value={path} spellCheck={false} onChange={(e) => setFile(e.target.value)} />
          </label>
        )}
        {!toNotion && known.has(path) && <p className={styles.help}>{t("exists", { path })}</p>}
      </form>
      <div className={styles.dialogFoot}>
        <span className={styles.grow} />
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={blocked || busy} onClick={() => void run()}>
          {t(mode.kind === "new" ? "create" : mode.kind === "move" ? "move" : "copy")}
        </Button>
      </div>
    </dialog>
  );
}
