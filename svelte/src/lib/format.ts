import type { AppMeta, WarningCounts } from './api.ts';
import { type Day, MONTHS, dayCount, parts, today } from './interval.ts';

const two = (n: number) => String(n).padStart(2, '0');

export const signed = (n: number) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '0');

export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** Compared with the previous period: "8.4%", "12%", or "+3" when that was zero. */
export function changeText(now: number, prev: number): string {
  if (now === prev) return '0%';
  if (prev === 0) return signed(now);
  const percent = Math.abs(((now - prev) / prev) * 100);
  return `${percent < 9.95 ? percent.toFixed(1) : Math.round(percent)}%`;
}

export function clock(iso: string): string {
  const d = new Date(iso);
  return `${two(d.getHours())}:${two(d.getMinutes())}`;
}

export function dateOf(iso: string): string {
  const d = new Date(iso);
  return `${MONTHS[d.getMonth()]} ${d.getDate()}, ${d.getFullYear()}`;
}

/** "Today 08:05", "Yesterday 08:05" or "Nov 2, 2026". */
export function when(iso: string, now = new Date()): string {
  const d = new Date(iso);
  if (d.toDateString() === now.toDateString()) return `Today ${clock(iso)}`;
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  if (d.toDateString() === yesterday.toDateString()) return `Yesterday ${clock(iso)}`;
  return dateOf(iso);
}

export const dateTime = (iso: string) => `${dateOf(iso)} · ${clock(iso)}`;

export function monthOf(iso: string): string {
  const d = new Date(iso);
  return `${MONTHS[d.getMonth()]} ${d.getFullYear()}`;
}

/** Time since a day: "3 days", "4 months" or "2 years". */
export function since(day: Day, now = today()): string {
  const days = dayCount({ from: day, to: now }) - 1;
  const [a, b] = [parts(day), parts(now)];
  const months = (b.y - a.y) * 12 + b.m - a.m - (b.d < a.d ? 1 : 0);
  if (months >= 24) return plural(Math.floor(months / 12), 'year');
  return months >= 1 ? plural(months, 'month') : plural(Math.max(0, days), 'day');
}

/** One text per kind of data warning. */
export function warningTexts(c: WarningCounts | null): string[] {
  const texts: string[] = [];
  if (!c) return texts;
  if (c.unmatched_charges) texts.push(plural(c.unmatched_charges, 'unmatched charge name'));
  if (c.multi_active_subs)
    texts.push(`${plural(c.multi_active_subs, 'merchant')} with multiple active subs`);
  if (c.shops_not_found) texts.push(`${plural(c.shops_not_found, 'shop')} not found by store-info`);
  if (c.missing_keys) texts.push(plural(c.missing_keys, 'missing key'));
  return texts;
}

/** First sync not done yet: there is nothing to show. */
export const isNew = (app: AppMeta) => app.sync.events_at === null;
