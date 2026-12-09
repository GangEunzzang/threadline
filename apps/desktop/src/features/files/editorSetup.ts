import { autocompletion, closeBrackets, closeBracketsKeymap, completionKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, foldGutter, foldKeymap, HighlightStyle, indentOnInput, syntaxHighlighting } from "@codemirror/language";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import type { Extension } from "@codemirror/state";
import { drawSelection, EditorView, highlightActiveLine, highlightActiveLineGutter, highlightSpecialChars, keymap, lineNumbers, rectangularSelection } from "@codemirror/view";
import { tags } from "@lezer/highlight";

const mix = (token: string, pct: number) => `color-mix(in srgb, var(${token}) ${pct}%, var(--tl-ink))`;

const theme = EditorView.theme({
  "&": { height: "100%", color: "var(--tl-ink)", backgroundColor: "var(--tl-panel)", fontSize: "12.5px" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--tl-mono)", lineHeight: "1.6" },
  ".cm-content": { caretColor: "var(--tl-accent)", padding: "8px 0" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--tl-accent)", borderLeftWidth: "2px" },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, ::selection": { backgroundColor: "var(--tl-accent-soft)" },
  ".cm-gutters": { backgroundColor: "var(--tl-panel)", color: "var(--tl-muted)", border: "none" },
  ".cm-lineNumbers .cm-gutterElement": { padding: "0 12px 0 16px", minWidth: "28px" },
  ".cm-activeLine": { backgroundColor: "color-mix(in srgb, var(--tl-soft) 60%, transparent)" },
  ".cm-activeLineGutter": { backgroundColor: "transparent", color: "var(--tl-ink)" },
  ".cm-foldPlaceholder": { backgroundColor: "var(--tl-soft)", border: "none", color: "var(--tl-muted)" },
  ".cm-selectionMatch": { backgroundColor: "color-mix(in srgb, var(--tl-accent-soft) 60%, transparent)" },
  "&.cm-focused .cm-matchingBracket": { backgroundColor: "var(--tl-accent-soft)", outline: "none" },
  ".cm-searchMatch": { backgroundColor: "var(--tl-you-soft)", outline: "1px solid var(--tl-you-line)" },
  ".cm-searchMatch-selected": { backgroundColor: "var(--tl-you-line)" },
  ".cm-panels": { backgroundColor: "var(--tl-sunken)", color: "var(--tl-ink)" },
  ".cm-panels-bottom": { borderTop: "1px solid var(--tl-line)" },
  ".cm-panel.cm-search": { padding: "6px 10px", fontFamily: "var(--tl-font)", fontSize: "12px" },
  ".cm-panel.cm-search input, .cm-panel.cm-search button": { fontSize: "12px", borderRadius: "6px" },
  ".cm-textfield": { border: "1px solid var(--tl-line)", backgroundColor: "var(--tl-panel)", color: "var(--tl-ink)" },
  ".cm-button": { backgroundImage: "none", backgroundColor: "var(--tl-soft)", border: "1px solid var(--tl-line)", color: "var(--tl-ink)" },
  ".cm-tooltip": { backgroundColor: "var(--tl-raised)", border: "1px solid var(--tl-line)", borderRadius: "8px", boxShadow: "var(--tl-shadow-pop)" },
  ".cm-tooltip-autocomplete > ul > li[aria-selected]": { backgroundColor: "var(--tl-accent-soft)", color: "var(--tl-ink)" },
});

const highlight = HighlightStyle.define([
  { tag: [tags.keyword, tags.controlKeyword, tags.moduleKeyword, tags.operatorKeyword, tags.definitionKeyword, tags.modifier], color: mix("--tl-accent", 80) },
  { tag: [tags.string, tags.special(tags.string), tags.regexp, tags.character, tags.inserted], color: mix("--tl-ok", 72) },
  { tag: [tags.number, tags.bool, tags.null, tags.atom, tags.literal, tags.typeName, tags.className, tags.standard(tags.name)], color: mix("--tl-you", 78) },
  { tag: [tags.function(tags.variableName), tags.function(tags.propertyName), tags.definition(tags.function(tags.variableName))], color: "var(--tl-ink)", fontWeight: "600" },
  { tag: [tags.propertyName, tags.attributeName, tags.labelName], color: "var(--tl-sub)" },
  { tag: [tags.tagName, tags.heading], color: mix("--tl-accent", 80), fontWeight: "600" },
  { tag: [tags.comment, tags.lineComment, tags.blockComment, tags.docComment], color: "var(--tl-muted)", fontStyle: "italic" },
  { tag: [tags.meta, tags.processingInstruction, tags.punctuation, tags.separator], color: "var(--tl-muted)" },
  { tag: tags.deleted, color: mix("--tl-bad", 80) },
  { tag: tags.link, color: "var(--tl-accent)", textDecoration: "underline" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strong, fontWeight: "700" },
  { tag: tags.invalid, color: "var(--tl-bad)" },
]);

/** The editor without a language; `plain` drops the costlier parts for very large files. */
export function baseExtensions(plain: boolean): Extension[] {
  const common = [
    lineNumbers(),
    highlightActiveLineGutter(),
    highlightSpecialChars(),
    drawSelection(),
    highlightActiveLine(),
    EditorView.lineWrapping,
    theme,
  ];
  if (plain) return [...common, keymap.of([...defaultKeymap, ...searchKeymap])];
  return [
    ...common,
    history(),
    foldGutter({ markerDOM: (open) => Object.assign(document.createElement("span"), { textContent: open ? "⌄" : "›", className: "cm-foldMarker" }) }),
    indentOnInput(),
    syntaxHighlighting(highlight, { fallback: true }),
    bracketMatching(),
    closeBrackets(),
    autocompletion({ activateOnTyping: false }),
    rectangularSelection(),
    highlightSelectionMatches(),
    keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...searchKeymap, ...historyKeymap, ...foldKeymap, ...completionKeymap, indentWithTab]),
  ];
}
