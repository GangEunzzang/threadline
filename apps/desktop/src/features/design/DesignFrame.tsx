import type { FeatureId } from "@threadline/api-client";
import { DesignFrame as Frame } from "../../shared/DesignFrame";
import { useDesignHtml } from "./api";

type Props = { repo: string; id: FeatureId; path: string; title: string; version: number; large?: boolean };

export function DesignFrame({ repo, id, path, title, version, large }: Props) {
  const html = useDesignHtml(repo, id, path, version);
  return <Frame html={html.data} title={title} large={large} error={html.error?.message} />;
}
