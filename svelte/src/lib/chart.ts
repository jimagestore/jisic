// Turns report columns into what the trend charts draw.
import type { PackInfo, ReviewSeriesAnswer, SeriesAnswer, Stats } from './api.ts';

export type Metric = 'events' | 'merchants' | 'subs' | 'onetime';
export interface Series {
  name: string;
  color: string;
  values: number[];
  /** Stands out from the other lines and is drawn above them. */
  main?: boolean;
}

const BLUE = '#3652ba';
const ORANGE = '#e08a45';
/** Tableau 10. The last one (gray) is for "Other". */
const PACK_COLORS = [
  '#4e79a7', '#f28e2b', '#e15759', '#76b7b2', '#59a14f',
  '#edc948', '#b07aa1', '#ff9da7', '#9c755f', '#bab0ac',
];
const UNMATCHED_COLOR = '#63625c';
/** The main color of Jisic, for our own app. */
const OWN_COLOR = '#9101ff';
/** Tableau 10 without red and purple, which look like other colors of the chart. */
const COMPETITOR_COLORS = [
  '#4e79a7', '#f28e2b', '#59a14f', '#76b7b2', '#edc948', '#ff9da7', '#9c755f', '#bab0ac',
];

export const sum = (list: number[]) => list.reduce((a, b) => a + b, 0);

/** Purchases whose charge name matches no pack. */
export const unmatchedPurchases = (s: Stats) => s.one_time - sum(s.one_time_by_pack);

/** Every pack keeps one color, by its place in the config. */
export interface PackGroup {
  name: string;
  color: string;
  value: (s: Stats) => number;
}

export function packGroups(packs: PackInfo[], stats: Stats[]): PackGroup[] {
  const own = packs.length > PACK_COLORS.length ? PACK_COLORS.length - 1 : packs.length;
  const groups: PackGroup[] = packs.slice(0, own).map((pack, i) => ({
    name: pack.name,
    color: PACK_COLORS[i]!,
    value: (s) => s.one_time_by_pack[i] ?? 0,
  }));
  if (own < packs.length) {
    groups.push({
      name: `Other (${packs.length - own} packs)`,
      color: PACK_COLORS.at(-1)!,
      value: (s) => sum(s.one_time_by_pack.slice(own)),
    });
  }
  if (stats.some((s) => unmatchedPurchases(s) > 0)) {
    groups.push({ name: 'Unmatched', color: UNMATCHED_COLOR, value: unmatchedPurchases });
  }
  return groups;
}

export function seriesOf(metric: Metric, data: SeriesAnswer): Series[] {
  const columns = data.columns.map((c) => c.stats);
  const line = (name: string, color: string, value: (s: Stats) => number): Series => ({
    name,
    color,
    values: columns.map(value),
  });
  switch (metric) {
    case 'events':
      return [
        line('Installs', BLUE, (s) => s.installs),
        line('Uninstalls', ORANGE, (s) => s.uninstalls),
      ];
    case 'merchants':
      return [line('Merchant growth', BLUE, (s) => s.merchants_gained - s.merchants_lost)];
    case 'subs':
      return [
        line('New subs', BLUE, (s) => sum(s.new_sub)),
        line('Lost subs', ORANGE, (s) => sum(s.lost_sub)),
      ];
    case 'onetime':
      return packGroups(data.packs, columns).map((g) => line(g.name, g.color, g.value));
  }
}

/** One line per app, in config order: our own app first. */
export function reviewSeries({ apps }: ReviewSeriesAnswer): Series[] {
  let competitors = 0;
  return apps.map((app) => ({
    name: app.name,
    color: app.own ? OWN_COLOR : COMPETITOR_COLORS[competitors++ % COMPETITOR_COLORS.length]!,
    values: app.new,
    main: app.own,
  }));
}

/** The smallest 1, 2, 2.5 or 5 x 10^n that is at least `v`, and at least 2. */
export function niceMax(v: number): number {
  if (v <= 2) return 2;
  const power = 10 ** Math.floor(Math.log10(v));
  return [1, 2, 2.5, 5, 10].map((f) => f * power).find((x) => x >= v)!;
}

export interface Scale {
  min: number;
  max: number;
  ticks: number[];
}

export function scaleOf(values: number[]): Scale {
  const low = Math.min(0, ...values);
  const max = niceMax(Math.max(0, ...values));
  if (low < 0) {
    const min = -niceMax(-low);
    return { min, max, ticks: [max, 0, min] };
  }
  return { min: 0, max, ticks: [max, max / 2, 0] };
}
