import { openUrl } from "@tauri-apps/plugin-opener";
import type { NotionCell, NotionColumn, NotionRow } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useMemo, useState } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { useNotionDatabase } from "../../../shared/notion";
import { boardColumn, cellOf, isImageIcon, lanes, nextSort, tint, viewRows, type Sort, type TagFilter } from "./notion";
import styles from "./Page.module.css";

const text: Dict<"table" | "board" | "views" | "filter" | "filterLabel" | "rows" | "rowsOne" | "none" | "noMatch" | "sortAsc" | "sortDesc" | "sortBy" | "open" | "openRow" | "loading" | "noValue" | "only" | "clearTag" | "yes" | "no" | "notRead" | "failed"> = {
  en: {
    table: "Table", board: "Board", views: "View", filter: "Filter rows", filterLabel: "Filter the rows of {name}", rows: "{n} rows", rowsOne: "1 row", none: "No rows yet.", noMatch: "No rows match.",
    sortAsc: "{name}, sorted ascending. Sort descending", sortDesc: "{name}, sorted descending. Clear the sort", sortBy: "Sort by {name}", open: "Open as a page", openRow: "Open {name}", loading: "Reading the database…",
    noValue: "No {name}", only: "Only {tag}", clearTag: "Show every {name}", yes: "Yes", no: "No", notRead: "This row isn’t a doc here yet. Sync to bring it in.", failed: "Couldn’t read this database: {error}",
  },
  ko: {
    table: "표", board: "보드", views: "보기", filter: "행 거르기", filterLabel: "{name}의 행 거르기", rows: "{n}행", rowsOne: "1행", none: "아직 행이 없어요.", noMatch: "맞는 행이 없어요.",
    sortAsc: "{name}, 오름차순 정렬. 내림차순으로 정렬", sortDesc: "{name}, 내림차순 정렬. 정렬 지우기", sortBy: "{name} 기준 정렬", open: "문서로 열기", openRow: "{name} 열기", loading: "데이터베이스를 읽는 중…",
    noValue: "{name} 없음", only: "{tag}만 보기", clearTag: "{name} 모두 보기", yes: "예", no: "아니요", notRead: "이 행은 아직 여기 문서가 아니에요. 동기화하면 가져와요.", failed: "이 데이터베이스를 읽지 못했어요: {error}",
  },
};

function Tag({ name, color, onPick, hint }: { name: string; color: string; onPick?: () => void; hint?: string }) {
  const { ink } = tint(color);
  const cls = `${styles.tag} ${ink ? (styles[`tag_${ink}`] ?? "") : ""}`;
  return onPick ? (
    <button className={cls} title={hint} onClick={(e) => (e.stopPropagation(), onPick())}>
      {name}
    </button>
  ) : (
    <span className={cls}>{name}</span>
  );
}

function CellView({ cell, column, onTag, flat }: { cell: NotionCell; column: NotionColumn; onTag?: (tag: string) => void; flat?: boolean }) {
  const t = useT(text);
  if (cell.checked != null) return <input type="checkbox" className={styles.todoBox} checked={cell.checked} readOnly disabled aria-label={cell.checked ? t("yes") : t("no")} />;
  if (cell.tags.length > 0) {
    return (
      <span className={styles.tags}>
        {cell.tags.map((tag) => (
          <Tag key={tag.name} name={tag.name} color={tag.color} onPick={onTag && ["select", "status", "multi_select"].includes(column.kind) ? () => onTag(tag.name) : undefined} hint={t("only", { tag: tag.name })} />
        ))}
      </span>
    );
  }
  if (cell.url && !flat) {
    const url = cell.url;
    return (
      <a className={styles.link} href={url} onClick={(e) => (e.preventDefault(), e.stopPropagation(), void openUrl(url).catch(() => undefined))}>
        {cell.text}
      </a>
    );
  }
  return <>{cell.text}</>;
}

function RowIcon({ row }: { row: NotionRow }) {
  if (row.icon && isImageIcon(row.icon)) return <img className={styles.iconImg} src={row.icon} alt="" width={16} height={16} />;
  if (row.icon) return <span className={styles.iconEmoji}>{row.icon}</span>;
  return <Icon name="docs" size={14} />;
}

/** A Notion database as a view of its own: a table with its properties as columns, or a board by status. Rows open as pages. */
export function DatabaseView({ repo, id, onOpenRow, onOpen, inline }: { repo: string; id: string; onOpenRow: (path: string) => void; onOpen?: () => void; inline?: boolean }) {
  const t = useT(text);
  const q = useNotionDatabase(repo, id);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>(null);
  const [tag, setTag] = useState<TagFilter>(null);
  const [mode, setMode] = useState<"table" | "board">("table");
  const db = q.data;
  const rows = useMemo(() => (db ? viewRows(db, query, sort, tag) : []), [db, query, sort, tag]);
  const by = db ? boardColumn(db.columns) : null;
  if (q.isError) return <p className={styles.unsupported}>{t("failed", { error: q.error.message })}</p>;
  if (!db) return <p className={styles.unsupported} aria-busy="true">{t("loading")}</p>;
  const view = mode === "board" && by ? "board" : "table";
  const openRow = (r: NotionRow) => r.path && onOpenRow(r.path);
  return (
    <section className={styles.db} aria-label={db.title} data-inline={inline || undefined}>
      <div className={styles.dbHead}>
        {inline && (
          <button className={styles.dbTitle} disabled={!onOpen} title={t("open")} onClick={onOpen}>
            <span className={styles.pageLinkIcon} aria-hidden>
              {db.icon && !isImageIcon(db.icon) ? <span className={styles.iconEmoji}>{db.icon}</span> : <Icon name="stack" size={14} />}
            </span>
            {db.title}
          </button>
        )}
        {by && (
          <div className={styles.dbViews} role="tablist" aria-label={t("views")}>
            {(["table", "board"] as const).map((m) => (
              <button key={m} role="tab" aria-selected={view === m} className={styles.dbView} onClick={() => setMode(m)}>
                {t(m)}
              </button>
            ))}
          </div>
        )}
        <span className={styles.dbSpacer} />
        {tag && (
          <button className={styles.dbChip} title={t("clearTag", { name: tag.column })} onClick={() => setTag(null)}>
            {tag.column}: {tag.tag}
            <Icon name="x" size={12} />
          </button>
        )}
        <label className={styles.dbFilter}>
          <Icon name="search" size={12} />
          <input type="search" value={query} placeholder={t("filter")} aria-label={t("filterLabel", { name: db.title })} onChange={(e) => setQuery(e.target.value)} />
        </label>
      </div>
      {view === "table" ? (
        <div className={styles.dbScroll}>
          <table className={styles.dbTable}>
            <thead>
              <tr>
                {db.columns.map((c) => {
                  const on = sort?.column === c.name ? sort.dir : null;
                  return (
                    <th key={c.name} scope="col" aria-sort={on === "asc" ? "ascending" : on === "desc" ? "descending" : "none"}>
                      <button className={styles.dbSort} aria-label={on === "asc" ? t("sortAsc", { name: c.name }) : on === "desc" ? t("sortDesc", { name: c.name }) : t("sortBy", { name: c.name })} onClick={() => setSort(nextSort(sort, c.name))}>
                        <span className={styles.dbColName}>{c.name}</span>
                        {on && (
                          <span className={styles.dbSortMark} data-dir={on} aria-hidden>
                            <Icon name="arrowDown" size={12} />
                          </span>
                        )}
                      </button>
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.page}>
                  {db.columns.map((c) =>
                    c.kind === "title" ? (
                      <th key={c.name} scope="row" className={styles.dbTitleCell}>
                        <button className={styles.dbRowOpen} disabled={!r.path} title={r.path ? t("open") : t("notRead")} aria-label={t("openRow", { name: r.title })} onClick={() => openRow(r)}>
                          <span className={styles.pageLinkIcon} aria-hidden>
                            <RowIcon row={r} />
                          </span>
                          <span className={styles.dbRowTitle}>{r.title}</span>
                        </button>
                      </th>
                    ) : (
                      <td key={c.name}>
                        <CellView cell={cellOf(r, c.name)} column={c} onTag={(name) => setTag({ column: c.name, tag: name })} />
                      </td>
                    ),
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        by && (
          <div className={styles.board}>
            {lanes(rows, by).map((lane) => (
              <section key={lane.name || "-"} className={styles.lane} aria-label={lane.name || t("noValue", { name: by.name })}>
                <h3 className={styles.laneHead}>
                  {lane.name ? <Tag name={lane.name} color={lane.color} /> : <span className={styles.laneNone}>{t("noValue", { name: by.name })}</span>}
                  <span className={styles.laneCount}>{lane.rows.length}</span>
                </h3>
                {lane.rows.map((r) => (
                  <button key={r.page} className={styles.laneCard} disabled={!r.path} title={r.path ? t("open") : t("notRead")} onClick={() => openRow(r)}>
                    <span className={styles.laneCardTitle}>
                      <span className={styles.pageLinkIcon} aria-hidden>
                        <RowIcon row={r} />
                      </span>
                      {r.title}
                    </span>
                    {db.columns
                      .filter((c) => c.kind !== "title" && c.name !== by.name && (cellOf(r, c.name).text || cellOf(r, c.name).checked != null))
                      .slice(0, 3)
                      .map((c) => (
                        <span key={c.name} className={styles.laneCardProp}>
                          <CellView cell={cellOf(r, c.name)} column={c} flat />
                        </span>
                      ))}
                  </button>
                ))}
              </section>
            ))}
          </div>
        )
      )}
      <p className={styles.dbFoot}>{db.rows.length === 0 ? t("none") : rows.length === 0 ? t("noMatch") : t.plural(rows.length, "rowsOne", "rows")}</p>
    </section>
  );
}
