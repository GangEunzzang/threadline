import { openUrl } from "@tauri-apps/plugin-opener";
import { Lexer, type Token, type Tokens } from "marked";
import { Fragment, useMemo, type ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { useDocImage } from "./api";
import { highlightCode, type CodePart } from "../../shared/highlight";
import { resolveLink, uniqueSlugger, type DiffBlock } from "./model";
import styles from "./DocMarkdown.module.css";

const text: Dict<"added" | "removed" | "notDoc" | "outside" | "noImage"> = {
  en: { added: "Added", removed: "Removed", notDoc: "Only Markdown docs open here", outside: "This link points outside the repository", noImage: "Image not found: {path}" },
  ko: { added: "추가", removed: "삭제", notDoc: "여기서는 마크다운 문서만 열려요", outside: "저장소 밖을 가리키는 링크예요", noImage: "이미지를 찾지 못했어요: {path}" },
};

export type DocContext = {
  repo: string;
  path: string;
  openDoc: (path: string, anchor: string | null) => void;
  scrollTo: (id: string) => void;
  /** Reads images and opens other files from somewhere other than the repository's docs, e.g. a feature folder. */
  files?: { image: (path: string) => Promise<string>; open: (path: string) => void };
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

function Blocks({ tokens, ctx, ids }: { tokens: Token[]; ctx: DocContext; ids: Map<Token, string> }) {
  return (
    <>
      {tokens.map((tok, i) => {
        switch (tok.type) {
          case "space":
          case "def":
            return null;
          case "heading": {
            const h = tok as Tokens.Heading;
            const Tag = `h${Math.min(Math.max(h.depth, 1), 6)}` as "h1";
            return (
              <Tag key={i} id={ids.get(tok)}>
                <Inline tokens={h.tokens} ctx={ctx} />
              </Tag>
            );
          }
          case "paragraph":
            return <p key={i}><Inline tokens={(tok as Tokens.Paragraph).tokens} ctx={ctx} /></p>;
          case "text":
            return <p key={i}>{"tokens" in tok && tok.tokens ? <Inline tokens={tok.tokens} ctx={ctx} /> : decodeEntities(tok.text)}</p>;
          case "code":
            return (
              <pre key={i} className={styles.pre}>
                <Code text={(tok as Tokens.Code).text} lang={(tok as Tokens.Code).lang} />
              </pre>
            );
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
                        {row.map((c, j) => (
                          <td key={j} className={align(c.align)}>
                            <Inline tokens={c.tokens} ctx={ctx} />
                          </td>
                        ))}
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

/** Read-only rendering of a doc. With `diff`, each block is marked kept, added or removed. */
export function DocMarkdown({ source, diff, ctx }: { source?: string; diff?: DiffBlock[]; ctx: DocContext }) {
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
          <Blocks key={i} tokens={p.tokens} ctx={ctx} ids={ids} />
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
