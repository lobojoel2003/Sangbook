import { describe, expect, it } from "vitest";
import { date, daysUntil, fromMg, fullName, lb, money, parseMoney, passphraseScore, seasonLabel, time, toMg, totalCents } from "./format";

describe("weights", () => {
  it("converts like the core", () => {
    expect(toMg(1, "lb")).toBe(453_592);
    expect(toMg(16, "oz")).toBe(453_592);
    expect(toMg(12.34, "g")).toBe(12_340);
    expect(fromMg(453_592, "lb")).toBeCloseTo(1, 5);
    expect(lb(toMg(1.2345, "lb"))).toBe("1.235 lb");
  });
});

describe("money", () => {
  it("formats and parses", () => {
    expect(money(123_456_789)).toBe("$1,234,567.89");
    expect(money(-60_800)).toBe("-$608.00");
    expect(money(null)).toBe("—");
    expect(parseMoney("$1,234.5")).toBe(123_450);
    expect(parseMoney("608")).toBe(60_800);
    expect(parseMoney("6.075")).toBeNull();
    expect(parseMoney("")).toBeNull();
  });

  it("matches the core's half-up rounding", () => {
    expect(totalCents(toMg(1, "lb"), 60_800)).toBe(60_800);
    expect(totalCents(toMg(0.735, "lb"), 18_500)).toBe(13_597);
    expect(totalCents(1, 226_796)).toBe(0);
    expect(totalCents(1, 226_797)).toBe(1);
    expect(totalCents(1000, null)).toBe(0);
  });
});

describe("dates", () => {
  it("formats ISO strings without time zone drift", () => {
    expect(date("2026-10-14")).toBe("Oct 14, 2026");
    expect(date("2026-10-14T13:05:00")).toBe("Oct 14, 2026");
    expect(time("2026-10-14T13:05:00")).toBe("1:05 PM");
    expect(time("2026-10-14T00:30:00")).toBe("12:30 AM");
    expect(daysUntil("2027-04-15", "2026-12-17")).toBe(119);
    expect(seasonLabel(2026)).toBe("2026–27");
  });
});

describe("misc", () => {
  it("names and passphrases", () => {
    expect(fullName({ first_name: "Jane", middle_name: "Marie", last_name: "Digger", suffix: null })).toBe("Jane Marie Digger");
    expect(passphraseScore("short")).toBe(0);
    expect(passphraseScore("correct horse battery staple")).toBeGreaterThanOrEqual(3);
  });
});
