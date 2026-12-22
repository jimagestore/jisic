import type { AppMeta, WarningCounts } from './api.ts';
import { MONTHS } from './interval.ts';

const two = (n: number) => String(n).padStart(2, '0');

export const signed = (n: number) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '0');

export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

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

/** One text per kind of data warning. */
export function warningTexts(c: WarningCounts): string[] {
  const texts: string[] = [];
  if (c.unmatched_charges) texts.push(plural(c.unmatched_charges, 'unmatched charge name'));
  if (c.multi_active_subs)
    texts.push(`${plural(c.multi_active_subs, 'merchant')} with multiple active subs`);
  if (c.shops_not_found) texts.push(`${plural(c.shops_not_found, 'shop')} not found by store-info`);
  if (c.missing_keys) texts.push(plural(c.missing_keys, 'missing key'));
  return texts;
}

/** First sync not done yet: there is nothing to show. */
export const isNew = (app: AppMeta) => app.sync.events_at === null;
