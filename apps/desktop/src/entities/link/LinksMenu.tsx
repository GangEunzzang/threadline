import { useMutation, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type FeatureView, type LinkKind } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { usePopover } from "../../shared/usePopover";
import styles from "./Link.module.css";
import { linksOf } from "./model";

const text: Dict<"links" | "title" | "none" | "paste" | "add" | "remove" | "open"> = {
  en: {
    links: "Links",
    title: "Pull requests, issues and pages tied to this feature",
    none: "No links yet. Paste a pull request, an issue or any page to find this feature by it later.",
    paste: "Paste an address…",
    add: "Add",
    remove: "Remove {label}",
    open: "Open {label}",
  },
  ko: {
    links: "링크",
    title: "이 기능에 연결된 PR, 이슈, 페이지",
    none: "아직 링크가 없어요. PR, 이슈, 페이지 주소를 붙이면 나중에 그 주소로 이 기능을 찾을 수 있어요.",
    paste: "주소 붙여 넣기…",
    add: "추가",
    remove: "{label} 떼기",
    open: "{label} 열기",
  },
};

const ICON: Record<LinkKind, "branch" | "comment" | "globe"> = { pull_request: "branch", issue: "comment", link: "globe" };

/** The feature header's Links button: what the feature is tied to, with attach and detach. */
export function LinksMenu({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const client = useQueryClient();
  const { open, setOpen, root, button } = usePopover<HTMLSpanElement>();
  const [url, setUrl] = useState("");
  const shown = linksOf(feature);
  const took = (f: FeatureView) => {
    client.setQueryData(keys.feature(repo, f.id), f);
    void client.invalidateQueries({ queryKey: keys.features(repo) });
  };
  const add = useMutation({
    mutationFn: () => call("references.add", { repo, id: feature.id, url: url.trim() }),
    onSuccess: (f) => {
      took(f);
      setUrl("");
    },
  });
  const remove = useMutation({ mutationFn: (u: string) => call("references.remove", { repo, id: feature.id, url: u }), onSuccess: took });
  const submit = () => {
    if (url.trim() && !add.isPending) add.mutate();
  };
  return (
    <span className={styles.wrap} ref={root}>
      <Button ref={button} kind="ghost" title={t("title")} aria-haspopup="dialog" aria-expanded={open} icon={<Icon name="bookmark" size={14} />} onClick={() => setOpen(!open)}>
        {t("links")}
        {shown.length > 0 && ` · ${shown.length}`}
      </Button>
      {open && (
        <div className={styles.menu} role="dialog" aria-label={t("links")}>
          {shown.length === 0 && <p className={styles.none}>{t("none")}</p>}
          {shown.map((s) => (
            <div key={s.url} className={styles.row}>
              <button className={styles.open} title={s.url} aria-label={t("open", { label: s.label })} onClick={() => void openUrl(s.url)}>
                <Icon name={ICON[s.kind]} size={14} />
                <span className={styles.label}>{s.label}</span>
                <span className={styles.detail}>{s.detail}</span>
              </button>
              {s.removable && (
                <button className={styles.remove} aria-label={t("remove", { label: s.label })} onClick={() => remove.mutate(s.url)} disabled={remove.isPending}>
                  <Icon name="x" size={12} />
                </button>
              )}
            </div>
          ))}
          <div className={styles.add}>
            <input
              className={styles.input}
              value={url}
              placeholder={t("paste")}
              aria-label={t("paste")}
              onChange={(e) => {
                setUrl(e.target.value);
                add.reset();
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.nativeEvent.isComposing) {
                  e.preventDefault();
                  submit();
                }
              }}
            />
            <Button kind="secondary" onClick={submit} disabled={!url.trim() || add.isPending}>
              {t("add")}
            </Button>
          </div>
          {(add.error ?? remove.error) && (
            <p className={styles.error} role="alert">
              {(add.error ?? remove.error)?.message}
            </p>
          )}
        </div>
      )}
    </span>
  );
}
