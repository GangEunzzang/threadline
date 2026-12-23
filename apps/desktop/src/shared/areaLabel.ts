import type { Dict, Lang } from "./i18n";

const areaNames: Dict<"Accounts and access" | "Messaging" | "Billing and sales" | "Scheduling" | "Content" | "Inventory and delivery" | "Insights" | "People" | "Marketing" | "Learning" | "Support" | "Data" | "Platform" | "Other" | "Domains"> = {
  en: {
    "Accounts and access": "Accounts and access",
    Messaging: "Messaging",
    "Billing and sales": "Billing and sales",
    Scheduling: "Scheduling",
    Content: "Content",
    "Inventory and delivery": "Inventory and delivery",
    Insights: "Insights",
    People: "People",
    Marketing: "Marketing",
    Learning: "Learning",
    Support: "Support",
    Data: "Data",
    Platform: "Platform",
    Other: "Other",
    Domains: "Domains",
  },
  ko: {
    "Accounts and access": "계정과 권한",
    Messaging: "메시지와 알림",
    "Billing and sales": "결제와 판매",
    Scheduling: "일정",
    Content: "콘텐츠",
    "Inventory and delivery": "재고와 배송",
    Insights: "통계와 기록",
    People: "사람과 조직",
    Marketing: "마케팅",
    Learning: "학습",
    Support: "상담과 지원",
    Data: "데이터",
    Platform: "플랫폼",
    Other: "기타",
    Domains: "도메인",
  },
};

/** An area's name on screen. The groups Threadline names itself follow the app's language; a name taken from the code or typed by a person stays as written. */
export function areaLabel(name: string, lang: Lang): string {
  return (areaNames[lang] as Record<string, string>)[name] ?? name;
}

/** Whether Threadline gave the area its name (Accounts and access, Platform, Other …), so the name follows the app's language. */
export function isBuiltinArea(name: string): boolean {
  return name in areaNames.en;
}

/** Whether an area's name is a word taken from the code (a folder, a service, the word several domains start with): one token, not a phrase someone wrote. */
export function isCodeArea(name: string): boolean {
  return !isBuiltinArea(name) && /^[A-Za-z][\w.-]*$/.test(name);
}

/** Which kind of name an area has, in the order the kinds are listed: Threadline's own, one a person wrote, one from the code, the catch-all. */
export const areaKind = (name: string): 0 | 1 | 2 | 3 => (name === "Other" ? 3 : isBuiltinArea(name) ? 0 : isCodeArea(name) ? 2 : 1);
const rank = areaKind;

/**
 * The one order every list of areas uses: Threadline's own groups by their name in the app's language, then names people wrote,
 * then names taken from the code, and Other last. So a list never alternates between languages.
 */
export function compareAreas(a: string, b: string, lang: Lang): number {
  return rank(a) - rank(b) || areaLabel(a, lang).localeCompare(areaLabel(b, lang), lang);
}

/** Area names (or things that have one) in the shared order. */
export function sortAreas<T>(items: readonly T[], name: (item: T) => string, lang: Lang): T[] {
  return [...items].sort((a, b) => compareAreas(name(a), name(b), lang));
}
