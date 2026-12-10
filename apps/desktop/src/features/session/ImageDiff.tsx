import type { FeatureId } from "@threadline/api-client";
import { ImageCompare } from "../../shared/ImageCompare";
import { useT, type Dict } from "../../shared/i18n";
import { useImage } from "./api";
import styles from "./Review.module.css";

const text: Dict<"loading"> = {
  en: { loading: "Loading the image…" },
  ko: { loading: "이미지 불러오는 중…" },
};

type Props = { repo: string; id: FeatureId; path: string; since: string | null; version: number };

/** A changed image, before and after. */
export function ImageDiff({ repo, id, path, since, version }: Props) {
  const t = useT(text);
  const before = useImage(repo, id, path, true, since, version);
  const after = useImage(repo, id, path, false, since, version);
  const error = before.error ?? after.error;
  if (error) return <p className={styles.note}>{error.message}</p>;
  if (before.isLoading || after.isLoading) return <p className={styles.note}>{t("loading")}</p>;
  return <ImageCompare before={before.data ?? null} after={after.data ?? null} name={path.split("/").pop() ?? path} />;
}
