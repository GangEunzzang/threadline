import type { BotConfig, BotKind, BotOutcome, BotSettings } from "@threadline/api-client";
import type { Tone } from "@threadline/ui";

export const KINDS: BotKind[] = ["slack", "github", "linear"];
export const NAME: Record<BotKind, string> = { slack: "Slack", github: "GitHub", linear: "Linear" };
export const LIMITS = [1, 2, 5] as const;
export const SLACK_APPS_URL = "https://api.slack.com/apps?new_app=1";

/** People or places typed as a list: commas, spaces or new lines between them. */
export function parseList(text: string): string[] {
  const seen = new Set<string>();
  return text
    .split(/[\s,]+/)
    .map((s) => s.trim())
    .filter((s) => s.length > 0 && !seen.has(s.toLowerCase()) && (seen.add(s.toLowerCase()), true));
}

export function listText(items: string[]): string {
  return items.join(", ");
}

export function withBot(settings: BotSettings, kind: BotKind, change: (b: BotConfig) => BotConfig): BotSettings {
  return { ...settings, bots: settings.bots.map((b) => (b.kind === kind ? change(b) : b)) };
}

export function toggled(list: string[], item: string): string[] {
  return list.includes(item) ? list.filter((x) => x !== item) : [...list, item];
}

export function outcomeTone(o: BotOutcome): Tone {
  if (o === "refused" || o === "failed") return "bad";
  if (o === "waiting") return "you";
  if (o === "started" || o === "approved" || o === "shipped") return "accent";
  if (o === "declined") return "neutral";
  return "ok";
}

/** A folder path's last part, for showing repositories by name. */
export function repoName(path: string): string {
  return path.split("/").filter(Boolean).pop() ?? path;
}

/** Turning a bot on with nobody allowed would make it refuse everyone: start with the signed-in person. */
export function turnedOn(bot: BotConfig, me: string | null, current: string | null): BotConfig {
  const people = !bot.anyone && bot.people.length === 0 && me ? [me] : bot.people;
  const repos = bot.repos.length === 0 && current ? [current] : bot.repos;
  return { ...bot, enabled: true, people, repos };
}
