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

/** Areas in the order every screen lists them: by the name on screen in the app's language, with Other last. */
export function compareAreas(a: string, b: string, lang: Lang): number {
  return Number(a === "Other") - Number(b === "Other") || areaLabel(a, lang).localeCompare(areaLabel(b, lang), lang);
}
