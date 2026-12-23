import { afterEach, describe, expect, it } from "vitest";
import { useLang } from "./i18n";
import { absoluteDate, ago, relativeTime, resetTime, since, timeAgo } from "./time";

const now = new Date(2026, 11, 23, 12, 0).getTime();
const MIN = 60_000;
const HOUR = 60 * MIN;
const DAY = 24 * HOUR;

afterEach(() => useLang.setState({ lang: "en" }));

describe("timeAgo", () => {
  it("is bare in an English cell and says ago in a sentence", () => {
    useLang.setState({ lang: "en" });
    expect(timeAgo(now - 3 * MIN, "compact", now)).toBe("3m");
    expect(timeAgo(now - 3 * MIN, "sentence", now)).toBe("3m ago");
    expect(relativeTime(now - 5 * HOUR, now)).toBe("5h");
    expect(ago(now - 6 * DAY, now)).toBe("6d ago");
    expect(ago(now - 10_000, now)).toBe("just now");
  });

  it("never reads as a day of the month in Korean", () => {
    useLang.setState({ lang: "ko" });
    expect(timeAgo(now - 6 * DAY, "compact", now)).toBe("6일 전");
    expect(timeAgo(now - 6 * DAY, "sentence", now)).toBe("6일 전");
    expect(timeAgo(now - 12 * HOUR, "compact", now)).toBe("12시간 전");
    expect(timeAgo(now - 19 * MIN, "sentence", now)).toBe("19분 전");
  });

  it("turns into a date after a week and never adds ago to it", () => {
    useLang.setState({ lang: "ko" });
    for (const variant of ["compact", "sentence"] as const) {
      const text = timeAgo(now - 15 * DAY, variant, now);
      expect(text).toBe("12월 8일");
      expect(text).not.toMatch(/전/);
    }
    useLang.setState({ lang: "en" });
    expect(ago(now - 15 * DAY, now)).toBe("Dec 8");
  });

  it("names the year when it is not this one", () => {
    useLang.setState({ lang: "en" });
    expect(absoluteDate(new Date(2025, 2, 4).getTime(), { now })).toBe("Mar 4, 2025");
    expect(absoluteDate(new Date(2026, 2, 4, 9, 5).getTime(), { now, time: true })).toBe("Mar 4 09:05");
  });

  it("follows the app's language, not the browser's", () => {
    useLang.setState({ lang: "ko" });
    expect(absoluteDate(new Date(2026, 10, 29).getTime(), { now })).toBe("11월 29일");
  });
});

describe("since and resetTime", () => {
  it("gives a length of time with no ago", () => {
    useLang.setState({ lang: "ko" });
    expect(since(now - 5 * MIN, now)).toBe("5분");
    expect(since(now - 3 * HOUR, now)).toBe("3시간");
  });

  it("writes the weekday out in Korean so Sunday is not read as a day count", () => {
    useLang.setState({ lang: "ko" });
    expect(resetTime(new Date(2026, 11, 27, 0, 0).getTime(), now)).toBe("일요일 00:00");
  });
});
