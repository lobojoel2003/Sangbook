// Display formatting shared across the interface.

import type { Condition, LandKind, RootType, WeightUnit } from "./types";

export const MG_PER_LB = 453_592.37;
const MG_PER: Record<WeightUnit, number> = { lb: MG_PER_LB, oz: 28_349.523125, g: 1000, kg: 1_000_000 };

export function toMg(value: number, unit: WeightUnit): number {
  return Math.round(value * MG_PER[unit]);
}

export function fromMg(mg: number, unit: WeightUnit): number {
  return mg / MG_PER[unit];
}

export function lb(mg: number, digits = 3): string {
  return `${(mg / MG_PER_LB).toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits })} lb`;
}

export function weight(mg: number, unit: WeightUnit = "lb"): string {
  const digits = unit === "g" ? 1 : unit === "oz" ? 2 : 3;
  return `${fromMg(mg, unit).toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits })} ${unit}`;
}

export function money(cents: number | null | undefined): string {
  if (cents == null) return "—";
  const neg = cents < 0;
  const s = (Math.abs(cents) / 100).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  return `${neg ? "-" : ""}$${s}`;
}

/** Parses `$1,234.5` → 123450 cents; null when blank or invalid. */
export function parseMoney(s: string): number | null {
  const t = s.replace(/[$,\s]/g, "");
  if (!t) return null;
  if (!/^-?\d+(\.\d{0,2})?$/.test(t)) return null;
  const [whole, frac = ""] = t.replace("-", "").split(".");
  const cents = Number(whole) * 100 + Number((frac + "00").slice(0, 2));
  return t.startsWith("-") ? -cents : cents;
}

/** Same rounding as the core: cents = round_half_up(mg × price / mg-per-lb). */
export function totalCents(weightMg: number, pricePerLbCents: number | null): number {
  if (pricePerLbCents == null) return 0;
  const num = BigInt(Math.round(weightMg)) * BigInt(Math.round(pricePerLbCents)) * 100n;
  const den = 45_359_237n;
  return Number((2n * num + den) / (2n * den));
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
export const MONTH_NAMES = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

function parts(iso: string): { y: number; m: number; d: number; hh: number; mm: number } {
  const [date, time = "00:00"] = iso.replace(" ", "T").split("T");
  const [y, m, d] = date.split("-").map(Number);
  const [hh, mm] = time.split(":").map(Number);
  return { y, m, d, hh: hh || 0, mm: mm || 0 };
}

export function date(iso: string | null | undefined): string {
  if (!iso) return "—";
  const { y, m, d } = parts(iso);
  return `${MONTHS[m - 1]} ${d}, ${y}`;
}

export function shortDate(iso: string | null | undefined): string {
  if (!iso) return "—";
  const { m, d } = parts(iso);
  return `${MONTHS[m - 1]} ${d}`;
}

export function time(iso: string | null | undefined): string {
  if (!iso) return "";
  const { hh, mm } = parts(iso);
  const h = hh % 12 === 0 ? 12 : hh % 12;
  return `${h}:${String(mm).padStart(2, "0")} ${hh < 12 ? "AM" : "PM"}`;
}

export function dateTime(iso: string | null | undefined): string {
  if (!iso) return "—";
  return `${date(iso)} · ${time(iso)}`;
}

export function daysUntil(iso: string, todayIso: string): number {
  const a = parts(todayIso);
  const b = parts(iso);
  return Math.round((Date.UTC(b.y, b.m - 1, b.d) - Date.UTC(a.y, a.m - 1, a.d)) / 86_400_000);
}

export function relativeDays(n: number): string {
  if (n === 0) return "today";
  if (n === 1) return "tomorrow";
  if (n === -1) return "yesterday";
  return n > 0 ? `in ${n} days` : `${-n} days ago`;
}

export const conditionLabel = (c: Condition) => (c === "green" ? "Green" : "Dry");
export const rootTypeLabel: Record<RootType, string> = { wild: "Wild", wild_simulated: "Wild-simulated", woodsgrown: "Woodsgrown", cultivated: "Cultivated" };
export const landLabel: Record<LandKind, string> = { private: "Landowner permission", own: "Digger's own land", public: "Public land permit" };

export function fullName(d: { first_name: string; middle_name?: string | null; last_name: string; suffix?: string | null }): string {
  return [d.first_name, d.middle_name, d.last_name, d.suffix].filter((s) => s && s.trim()).join(" ");
}

export function initials(d: { first_name: string; last_name: string }): string {
  return `${d.first_name.charAt(0)}${d.last_name.charAt(0)}`.toUpperCase();
}

export function address(d: { street: string; city: string; state: string; zip: string }): string {
  const cityState = [d.city, d.state].filter(Boolean).join(", ");
  return [d.street, [cityState, d.zip].filter(Boolean).join(" ")].filter(Boolean).join(", ");
}

/** A rough passphrase strength score from 0 to 4. */
export function passphraseScore(p: string): number {
  let score = 0;
  if (p.length >= 8) score++;
  if (p.length >= 14) score++;
  if (/[a-z]/.test(p) && /[A-Z0-9]/.test(p)) score++;
  if (/\s/.test(p.trim()) || /[^a-zA-Z0-9]/.test(p)) score++;
  return Math.min(score, 4);
}

export function seasonLabel(season: number): string {
  return `${season}–${String((season + 1) % 100).padStart(2, "0")}`;
}

export function todayIso(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}
