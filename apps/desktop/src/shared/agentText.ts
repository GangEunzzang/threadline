/** The fenced blocks agents write for Threadline to read. Keep in step with `without_blocks` in tl-core's spec.rs. */
const BLOCKS = "questions|criteria|suggestions|pins|notes|spec";
const CLOSED = new RegExp("```(?:" + BLOCKS + ")\\b[\\s\\S]*?```", "g");
const OPEN = new RegExp("```(?:" + BLOCKS + ")\\b[\\s\\S]*$");

/** Agents end some replies with blocks for Threadline; people read the rest. A block still streaming in is hidden too. */
export function withoutBlocks(text: string): string {
  return text.replace(CLOSED, "").replace(OPEN, "").trim();
}

/** The reply carries a whole spec draft, which lives in the Spec tab instead of the chat. */
export function hasSpecDraft(text: string): boolean {
  return /```spec\b/.test(text);
}

const RULE = /^\s{0,3}(?:-{3,}|\*{3,}|_{3,})\s*$/;
const TRANSLATION = /^\s*(?:#{1,6}\s*)?(?:\*\*|__)?\s*(?:한국어\s*(?:해석|번역|버전|요약)?|영어\s*(?:원문|번역|버전)?|번역|korean(?:\s+(?:translation|version))?|english(?:\s+(?:translation|version))?|translation)\s*(?:\*\*|__)?\s*[:：]?\s*(?:\*\*|__)?\s*$/i;

const hangul = (text: string) => {
  const letters = text.replace(/```[\s\S]*?```|`[^`]*`/g, "").match(/[A-Za-z\uac00-\ud7a3]/g) ?? [];
  return letters.length === 0 ? 0 : letters.filter((c) => c >= "\uac00").length / letters.length;
};

/**
 * Some agents answer twice in one message: the answer, a rule, a line such as "Korean translation:", then the same answer in
 * the other language. `shown` is the half in the app's language and `original` the other one; null when the message isn't
 * two halves in two languages.
 */
export function splitTranslation(text: string, lang: "en" | "ko"): { shown: string; original: string } | null {
  const lines = text.split("\n");
  let fence = false;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] ?? "";
    if (/^\s*(```|~~~)/.test(line)) fence = !fence;
    if (fence || !TRANSLATION.test(line)) continue;
    let before = i - 1;
    while (before >= 0 && !(lines[before] ?? "").trim()) before--;
    const ruled = before >= 0 && RULE.test(lines[before] ?? "");
    if (!ruled && (i === 0 || (lines[i - 1] ?? "").trim())) continue;
    const first = lines.slice(0, ruled ? before : i).join("\n").trim();
    const second = lines.slice(i + 1).join("\n").trim();
    if (!first || !second) continue;
    const [a, b] = [hangul(first), hangul(second)];
    if (Math.abs(a - b) < 0.4) continue;
    const korean = a > b ? first : second;
    const other = a > b ? second : first;
    return lang === "ko" ? { shown: korean, original: other } : { shown: other, original: korean };
  }
  return null;
}
