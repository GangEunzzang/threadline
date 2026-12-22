import { openUrl } from "@tauri-apps/plugin-opener";
import { Lexer, type Token, type Tokens } from "marked";
import { Icon } from "@threadline/ui";
import { Fragment, useMemo, useState, type ReactNode } from "react";
import { useMermaid } from "../../shared/mermaid";
import { useT, type Dict } from "../../shared/i18n";
import { useDocImage } from "./api";
import { highlightCode, type CodePart } from "../../shared/highlight";
import { resolveLink, uniqueSlugger, type DiffBlock } from "./model";
import styles from "./DocMarkdown.module.css";

const text: Dict<"added" | "removed" | "notDoc" | "outside" | "noImage" | "copy" | "copied" | "drawing" | "diagram"> = {
  en: { added: "Added", removed: "Removed", notDoc: "Only Markdown docs open here", outside: "This link points outside the repository", noImage: "Image not found: {path}", copy: "Copy", copied: "Copied", drawing: "Drawing…", diagram: "Diagram" },
  ko: { added: "추가", removed: "삭제", notDoc: "여기서는 마크다운 문서만 열려요", outside: "저장소 밖을 가리키는 링크예요", noImage: "이미지를 찾지 못했어요: {path}", copy: "복사", copied: "복사함", drawing: "그리는 중…", diagram: "다이어그램" },
};

const METHOD = /^(GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS|ANY)\s+(\S.*)$/;
const METHODS = new Set(["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "ANY"]);

function MethodChip({ method }: { method: string }) {
  return <span className={`${styles.method} ${styles[`method_${method.toLowerCase()}`] ?? ""}`}>{method}</span>;
}

function CodeBlock({ code, lang }: { code: string; lang?: string }) {
  const t = useT(text);
  const [copied, setCopied] = useState(false);
  return (
    <div className={styles.codeBlock}>
      <pre className={styles.pre}>
        <Code text={code} lang={lang} />
      </pre>
      <button
        className={styles.copy}
        aria-label={copied ? t("copied") : t("copy")}
        title={copied ? t("copied") : t("copy")}
        onClick={() =>
          void navigator.clipboard.writeText(code).then(() => {
            setCopied(true);
            window.setTimeout(() => setCopied(false), 1500);
          })
        }
      >
        <Icon name={copied ? "check" : "copy"} size={12} />
      </button>
    </div>
  );
}

function Diagram({ source }: { source: string }) {
  const t = useT(text);
  const drawn = useMermaid(source);
  if (drawn && "error" in drawn) return <CodeBlock code={source} lang="mermaid" />;
  if (!drawn) return <p className={styles.drawing}>{t("drawing")}</p>;
  return <div className={styles.diagram} role="img" aria-label={t("diagram")} dangerouslySetInnerHTML={{ __html: drawn.svg }} />;
}

const plainText = (tokens: Token[]): string => tokens.map((t) => ("tokens" in t && t.tokens ? plainText(t.tokens) : "text" in t ? String(t.text) : "")).join("");

export type DocContext = {
  repo: string;
  path: string;
  openDoc: (path: string, anchor: string | null) => void;
  scrollTo: (id: string) => void;
  /** Reads images and opens other files from somewhere other than the repository's docs, e.g. a feature folder. */
  files?: { image: (path: string) => Promise<string>; open: (path: string) => void };
  /** Shows a file of the repository that isn't a doc, at a line. */
  openFile?: (path: string, line: number) => void;
};

const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " ", "#39": "'" };

export function decodeEntities(s: string): string {
  return s.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+\d*);/gi, (m, name: string) => {
    if (name.startsWith("#x") || name.startsWith("#X")) return String.fromCodePoint(parseInt(name.slice(2), 16));
    if (name.startsWith("#") && name !== "#39") return String.fromCodePoint(parseInt(name.slice(1), 10));
    return ENTITIES[name.toLowerCase()] ?? m;
  });
}

const tagText = (html: string) => decodeEntities(html.replace(/<[^>]*>/g, "")).trim();
const imgSources = (html: string) => [...html.matchAll(/<img\b[^>]*?\bsrc\s*=\s*["']([^"']+)["'][^>]*>/gi)].map((m) => ({ src: m[1] ?? "", alt: /\balt\s*=\s*["']([^"']*)["']/i.exec(m[0])?.[1] ?? "" }));

function Image({ ctx, href, alt }: { ctx: DocContext; href: string; alt: string }) {
  const t = useT(text);
  const target = resolveLink(ctx.path, href);
  const local = target.kind === "file" || target.kind === "doc" ? target.path : null;
  const data = useDocImage(ctx.repo, local, ctx.files?.image);
  if (target.kind === "external") return <img className={styles.img} src={target.url} alt={alt} />;
  if (!local) return null;
  if (data.isError) return <span className={styles.missing}>{t("noImage", { path: local })}</span>;
  if (!data.data) return <span className={styles.imgLoading} aria-busy="true" />;
  return <img className={styles.img} src={data.data} alt={alt} />;
}

function Link({ ctx, href, title, children }: { ctx: DocContext; href: string; title?: string | null; children: ReactNode }) {
  const t = useT(text);
  const target = resolveLink(ctx.path, href);
  if (target.kind === "file" && ctx.files) {
    const open = ctx.files.open;
    return (
      <a className={styles.link} href={href} title={title ?? target.path} onClick={(e) => (e.preventDefault(), open(target.path))}>
        {children}
      </a>
    );
  }
  if (target.kind === "file" && ctx.openFile) {
    const peek = ctx.openFile;
    return (
      <a className={styles.link} href={href} title={title ?? target.path} onClick={(e) => (e.preventDefault(), peek(target.path, target.line))}>
        {children}
      </a>
    );
  }
  if (target.kind === "file" || target.kind === "outside") {
    return (
      <span className={styles.deadLink} title={target.kind === "file" ? t("notDoc") : t("outside")}>
        {children}
      </span>
    );
  }
  const go = (e: React.MouseEvent) => {
    e.preventDefault();
    if (target.kind === "external") void openUrl(target.url);
    else if (target.kind === "anchor") ctx.scrollTo(target.id);
    else ctx.openDoc(target.path, target.anchor);
  };
  return (
    <a className={styles.link} href={href} title={title ?? (target.kind === "external" ? target.url : undefined)} onClick={go}>
      {children}
    </a>
  );
}

const scopeClass = (scope: string | null) =>
  scope
    ?.split(" ")
    .map((s) => styles[`hl_${s.replace(/[^a-z_]/gi, "_")}`])
    .filter(Boolean)
    .join(" ") || undefined;

function Parts({ parts }: { parts: CodePart[] }) {
  return (
    <>
      {parts.map((p, i) =>
        p.parts ? (
          <span key={i} className={scopeClass(p.scope)}>
            <Parts parts={p.parts} />
          </span>
        ) : (
          <Fragment key={i}>{p.text}</Fragment>
        ),
      )}
    </>
  );
}

function Code({ text, lang }: { text: string; lang?: string }) {
  const parts = useMemo(() => highlightCode(text, lang), [text, lang]);
  return <code>{parts ? <Parts parts={parts} /> : text}</code>;
}

function Inline({ tokens, ctx }: { tokens: Token[]; ctx: DocContext }) {
  return (
    <>
      {tokens.map((tok, i) => {
        switch (tok.type) {
          case "text":
            return "tokens" in tok && tok.tokens ? <Inline key={i} tokens={tok.tokens} ctx={ctx} /> : <Fragment key={i}>{decodeEntities(tok.text)}</Fragment>;
          case "escape":
            return <Fragment key={i}>{tok.text}</Fragment>;
          case "strong":
            return <strong key={i}><Inline tokens={(tok as Tokens.Strong).tokens} ctx={ctx} /></strong>;
          case "em":
            return <em key={i}><Inline tokens={(tok as Tokens.Em).tokens} ctx={ctx} /></em>;
          case "del":
            return <del key={i}><Inline tokens={(tok as Tokens.Del).tokens} ctx={ctx} /></del>;
          case "codespan":
            return <code key={i}>{decodeEntities(tok.text)}</code>;
          case "br":
            return <br key={i} />;
          case "link": {
            const l = tok as Tokens.Link;
            return (
              <Link key={i} ctx={ctx} href={l.href} title={l.title}>
                <Inline tokens={l.tokens} ctx={ctx} />
              </Link>
            );
          }
          case "image": {
            const im = tok as Tokens.Image;
            return <Image key={i} ctx={ctx} href={im.href} alt={im.text} />;
          }
          case "html":
            if (/^<br\s*\/?>$/i.test(tok.text.trim())) return <br key={i} />;
            return imgSources(tok.text).map((s, j) => <Image key={`${i}-${j}`} ctx={ctx} href={s.src} alt={s.alt} />);
          case "checkbox":
            return <input key={i} type="checkbox" checked={(tok as Tokens.Checkbox).checked} readOnly disabled className={styles.check} />;
          default:
            return "text" in tok && typeof tok.text === "string" ? <Fragment key={i}>{decodeEntities(tok.text)}</Fragment> : null;
        }
      })}
    </>
  );
}

const collapse = (s: string) => s.split(/\s+/).filter(Boolean).join(" ");

function Blocks({ tokens, ctx, ids, marks }: { tokens: Token[]; ctx: DocContext; ids: Map<Token, string>; marks?: (raw: string) => ReactNode }) {
  return (
    <>
      {tokens.map((tok, i) => {
        const mark = marks && tok.type !== "space" && tok.type !== "def" ? marks(collapse(tok.raw)) : null;
        if (mark) {
          return (
            <div key={i} className={styles.marked}>
              <Blocks tokens={[tok]} ctx={ctx} ids={ids} />
              {mark}
            </div>
          );
        }
        switch (tok.type) {
          case "space":
          case "def":
            return null;
          case "heading": {
            const h = tok as Tokens.Heading;
            const Tag = `h${Math.min(Math.max(h.depth, 1), 6)}` as "h1";
            const route = h.depth >= 2 ? METHOD.exec(h.text.trim()) : null;
            return (
              <Tag key={i} id={ids.get(tok)} className={route ? styles.endpoint : undefined}>
                {route ? (
                  <>
                    <MethodChip method={route[1] ?? ""} />
                    <span className={styles.route}>{route[2]}</span>
                  </>
                ) : (
                  <Inline tokens={h.tokens} ctx={ctx} />
                )}
              </Tag>
            );
          }
          case "paragraph":
            return <p key={i}><Inline tokens={(tok as Tokens.Paragraph).tokens} ctx={ctx} /></p>;
          case "text":
            return <p key={i}>{"tokens" in tok && tok.tokens ? <Inline tokens={tok.tokens} ctx={ctx} /> : decodeEntities(tok.text)}</p>;
          case "code": {
            const c = tok as Tokens.Code;
            return c.lang === "mermaid" ? <Diagram key={i} source={c.text} /> : <CodeBlock key={i} code={c.text} lang={c.lang} />;
          }
          case "hr":
            return <hr key={i} />;
          case "checkbox":
            return <Inline key={i} tokens={[tok]} ctx={ctx} />;
          case "blockquote":
            return (
              <blockquote key={i}>
                <Blocks tokens={(tok as Tokens.Blockquote).tokens} ctx={ctx} ids={ids} />
              </blockquote>
            );
          case "list": {
            const l = tok as Tokens.List;
            const List = l.ordered ? "ol" : "ul";
            return (
              <List key={i} start={l.ordered && typeof l.start === "number" && l.start !== 1 ? l.start : undefined} className={l.items.some((it) => it.task) ? styles.tasks : undefined}>
                {l.items.map((it, j) => (
                  <li key={j}>
                    {l.loose ? (
                      <Blocks tokens={it.tokens} ctx={ctx} ids={ids} />
                    ) : (
                      it.tokens.map((x, k) => (x.type === "text" || x.type === "checkbox" ? <Inline key={k} tokens={[x]} ctx={ctx} /> : <Blocks key={k} tokens={[x]} ctx={ctx} ids={ids} />))
                    )}
                  </li>
                ))}
              </List>
            );
          }
          case "table": {
            const tb = tok as Tokens.Table;
            const align = (a: string | null) => (a === "center" ? styles.center : a === "right" ? styles.right : undefined);
            return (
              <div key={i} className={styles.tableWrap}>
                <table>
                  <thead>
                    <tr>
                      {tb.header.map((c, j) => (
                        <th key={j} className={align(c.align)}>
                          <Inline tokens={c.tokens} ctx={ctx} />
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {tb.rows.map((row, r) => (
                      <tr key={r}>
                        {row.map((c, j) => {
                          const cellText = plainText(c.tokens).trim();
                          return (
                            <td key={j} className={align(c.align)}>
                              {METHODS.has(cellText) ? <MethodChip method={cellText} /> : <Inline tokens={c.tokens} ctx={ctx} />}
                            </td>
                          );
                        })}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            );
          }
          case "html": {
            const images = imgSources(tok.text);
            const words = tagText(tok.text);
            if (images.length === 0 && !words) return null;
            return (
              <p key={i}>
                {images.map((s, j) => (
                  <Image key={j} ctx={ctx} href={s.src} alt={s.alt} />
                ))}
                {words}
              </p>
            );
          }
          default:
            return null;
        }
      })}
    </>
  );
}

function headingIds(parts: { kind: DiffBlock["kind"]; tokens: Token[] }[]): Map<Token, string> {
  const ids = new Map<Token, string>();
  const slug = uniqueSlugger();
  const walk = (tokens: Token[]) => {
    for (const tok of tokens) {
      if (tok.type === "heading") ids.set(tok, slug((tok as Tokens.Heading).text.replace(/[*_`]/g, "")));
      else if (tok.type === "blockquote") walk((tok as Tokens.Blockquote).tokens);
    }
  };
  for (const p of parts) if (p.kind !== "remove") walk(p.tokens);
  return ids;
}

/** Read-only rendering of a doc. With `diff`, each block is marked kept, added or removed. `marks` adds something after a top-level block, keyed by its Markdown with whitespace collapsed. */
export function DocMarkdown({ source, diff, ctx, marks }: { source?: string; diff?: DiffBlock[]; ctx: DocContext; marks?: (raw: string) => ReactNode }) {
  const t = useT(text);
  const parts = useMemo(
    () => (diff ?? [{ kind: "same" as const, raw: source ?? "" }]).map((d) => ({ kind: d.kind, tokens: Lexer.lex(d.raw) as Token[] })),
    [diff, source],
  );
  const ids = useMemo(() => headingIds(parts), [parts]);
  return (
    <div className={styles.doc} data-selectable>
      {parts.map((p, i) =>
        p.kind === "same" ? (
          <Blocks key={i} tokens={p.tokens} ctx={ctx} ids={ids} marks={marks} />
        ) : (
          <div key={i} className={p.kind === "add" ? styles.add : styles.remove}>
            <span className={styles.srOnly}>{p.kind === "add" ? t("added") : t("removed")}</span>
            <Blocks tokens={p.tokens} ctx={ctx} ids={ids} />
          </div>
        ),
      )}
    </div>
  );
}
