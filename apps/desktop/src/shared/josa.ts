const DIGIT_FINAL = [true, true, false, true, false, false, true, true, true, false];
const DIGIT_RIEUL = [false, true, false, false, false, false, false, true, true, false];
const CLOSERS = new Set(["”", "’", '"', "'", "`", "」", "』", "»", "*", "_", " ", "\u00a0"]);
const OPEN: Record<string, string> = { ")": "(", "]": "[" };

export type Final = { final: boolean; rieul: boolean };

const NONE: Final = { final: false, rieul: false };

function latin(word: string): Final {
  const last = word[word.length - 1] ?? "";
  const lower = last.toLowerCase();
  const upper = word === word.toUpperCase();
  const spelled = word.length === 1 || (word.length <= 5 && upper);
  if (spelled) return { final: "lmnr".includes(lower), rieul: lower === "l" || lower === "r" };
  const w = word.toLowerCase();
  const before = w[w.length - 2] ?? "";
  if (lower === "l") return { final: true, rieul: true };
  if (lower === "m" || lower === "n") return { final: true, rieul: false };
  if (w.endsWith("ng") || w.endsWith("ck")) return { final: true, rieul: false };
  if (lower === "e" && !upper && "lmn".includes(before) && w.length > 3) return { final: true, rieul: before === "l" };
  if ("kpt".includes(lower) && "aeiou".includes(before)) return { final: true, rieul: false };
  return NONE;
}

/** Whether the last sound of `text` is a final consonant, and whether that consonant is ㄹ. Closing quotes and a trailing parenthesis are skipped. */
export function finalOf(text: string): Final {
  let end = text.length;
  for (;;) {
    const c = text[end - 1];
    if (c === undefined) return NONE;
    if (CLOSERS.has(c)) {
      end -= 1;
      continue;
    }
    const open = OPEN[c];
    const at = open ? text.lastIndexOf(open, end - 1) : -1;
    if (at > 0) {
      end = at;
      continue;
    }
    break;
  }
  const c = text[end - 1] ?? "";
  const code = c.charCodeAt(0);
  if (code >= 0xac00 && code <= 0xd7a3) {
    const jong = (code - 0xac00) % 28;
    return { final: jong !== 0, rieul: jong === 8 };
  }
  if (c >= "0" && c <= "9") {
    const d = Number(c);
    return { final: DIGIT_FINAL[d] ?? false, rieul: DIGIT_RIEUL[d] ?? false };
  }
  if (/[a-z]/i.test(c)) return latin(/[a-z]+$/i.exec(text.slice(0, end))?.[0] ?? c);
  return NONE;
}

const FORMS: Record<string, [string, string]> = {
  "이(가)": ["이", "가"],
  "가(이)": ["이", "가"],
  "을(를)": ["을", "를"],
  "를(을)": ["을", "를"],
  "은(는)": ["은", "는"],
  "는(은)": ["은", "는"],
  "과(와)": ["과", "와"],
  "와(과)": ["과", "와"],
  "(으)로": ["으로", "로"],
  "(이)": ["이", ""],
};

export const JOSA = /이\(가\)|가\(이\)|을\(를\)|를\(을\)|은\(는\)|는\(은\)|과\(와\)|와\(과\)|\(으\)로|\(이\)/g;

/** The particle a marker such as `이(가)` or `(으)로` stands for after `before`. */
export function pick(marker: string, before: string): string {
  const forms = FORMS[marker];
  if (!forms) return marker;
  const { final, rieul } = finalOf(before);
  return (marker === "(으)로" ? final && !rieul : final) ? forms[0] : forms[1];
}

/** `text` with every particle marker resolved from the word before it. */
export function josa(text: string): string {
  if (!text.includes("(")) return text;
  const marks = text.match(JOSA);
  if (!marks) return text;
  let out = "";
  text.split(JOSA).forEach((part, i) => {
    out += part;
    const m = marks[i];
    if (m) out += pick(m, out);
  });
  return out;
}
