export { DocsScreen } from "./DocsScreen";
export { DocMarkdown, type DocContext } from "./DocMarkdown";
export { RulesScreen } from "./rules/RulesScreen";

import { lazy } from "react";
export type { MarkdownFieldProps } from "./editor/MarkdownField";
/** The block editor over a piece of Markdown that isn't a file; loaded when first shown. */
export const MarkdownField = lazy(() => import("./editor/MarkdownField"));
export { MarkdownView } from "./MarkdownView";
