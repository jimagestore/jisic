// Date ranges and chart groups. Days are "YYYY-MM-DD" on the clock of the viewer.

export type Day = string;
export interface Range {
  from: Day;
  to: Day;
}
export type Group = 'day' | '3d' | 'week' | 'month' | 'quarter' | 'year';
export interface Preset extends Range {
  id: string;
  label: string;
}

const MS_PER_DAY = 86_400_000;
export const MONTHS = [
  'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec',
] as const;

// Date math runs in UTC on purpose: it is only calendar math, and UTC has no
// daylight saving.
const toUtc = (day: Day) => new Date(`${day}T00:00:00Z`);
const fromUtc = (date: Date): Day => date.toISOString().slice(0, 10);

/** Months outside 0-11 move into the next or previous years. */
export const makeDay = (year: number, month: number, day: number): Day =>
  fromUtc(new Date(Date.UTC(year, month, day)));

export function parts(day: Day): { y: number; m: number; d: number } {
  const date = toUtc(day);
  return { y: date.getUTCFullYear(), m: date.getUTCMonth(), d: date.getUTCDate() };
}

export function today(now = new Date()): Day {
  return makeDay(now.getFullYear(), now.getMonth(), now.getDate());
}

export function addDays(day: Day, days: number): Day {
  return fromUtc(new Date(toUtc(day).getTime() + days * MS_PER_DAY));
}

/** Both ends included. */
export function dayCount({ from, to }: Range): number {
  return Math.round((toUtc(to).getTime() - toUtc(from).getTime()) / MS_PER_DAY) + 1;
}

/** The last `count` days, today included. */
const lastDays = (now: Day, count: number): Range => ({ from: addDays(now, 1 - count), to: now });

/** Whole calendar months before the current one. */
function lastMonths(now: Day, count: number): Range {
  const { y, m } = parts(now);
  return { from: makeDay(y, m - count, 1), to: makeDay(y, m, 0) };
}

export function reportPresets(now = today()): Preset[] {
  return [
    { id: '7d', label: 'Last 7 days', ...lastDays(now, 7) },
    { id: '1m', label: 'Last month', ...lastMonths(now, 1) },
    { id: '3m', label: 'Last 3 months', ...lastMonths(now, 3) },
    { id: '12m', label: 'Last 12 months', ...lastMonths(now, 12) },
  ];
}

export function chartPresets(now = today()): Preset[] {
  return [
    { id: '30d', label: 'Last 30 days', ...lastDays(now, 30) },
    { id: '90d', label: 'Last 90 days', ...lastDays(now, 90) },
    { id: '6m', label: 'Last 6 months', ...lastMonths(now, 6) },
    { id: '12m', label: 'Last 12 months', ...lastMonths(now, 12) },
    { id: '24m', label: 'Last 24 months', ...lastMonths(now, 24) },
  ];
}

export function defaultReportRange(now = today()): Range {
  return lastMonths(now, 1);
}

export const sameRange = (a: Range, b: Range) => a.from === b.from && a.to === b.to;

export function dayLabel(day: Day, withYear = false): string {
  const { y, m, d } = parts(day);
  return `${MONTHS[m]} ${d}${withYear ? `, ${y}` : ''}`;
}

export function rangeLabel({ from, to }: Range): string {
  if (from === to) return dayLabel(from, true);
  const sameYear = from.slice(0, 4) === to.slice(0, 4);
  return `${dayLabel(from, !sameYear)} – ${dayLabel(to, true)}`;
}

export const GROUPS: { id: Group; label: string }[] = [
  { id: 'day', label: 'Day' },
  { id: '3d', label: '3 days' },
  { id: 'week', label: 'Week' },
  { id: 'month', label: 'Month' },
  { id: 'quarter', label: 'Quarter' },
  { id: 'year', label: 'Year' },
];

export const groupName = (group: Group) => (group === '3d' ? '3 days' : group);

/** Monday of the week, as a day number. */
function weekNumber(day: Day): number {
  // 1970-01-05 was a Monday.
  return Math.floor((toUtc(day).getTime() / MS_PER_DAY - 4) / 7);
}

/** Number of columns the server returns: every period the range touches. */
export function columnCount(range: Range, group: Group): number {
  const [a, b] = [parts(range.from), parts(range.to)];
  const quarter = (p: { y: number; m: number }) => p.y * 4 + Math.floor(p.m / 3);
  switch (group) {
    case 'day':
      return dayCount(range);
    case '3d':
      return Math.ceil(dayCount(range) / 3);
    case 'week':
      return weekNumber(range.to) - weekNumber(range.from) + 1;
    case 'month':
      return b.y * 12 + b.m - (a.y * 12 + a.m) + 1;
    case 'quarter':
      return quarter(b) - quarter(a) + 1;
    case 'year':
      return b.y - a.y + 1;
  }
}

/** Whether the viewer may pick this group: 2 to 62 columns, or a single day. */
export function groupAllowed(range: Range, group: Group): boolean {
  const n = columnCount(range, group);
  return n <= 62 && (n >= 2 || group === 'day');
}

/** The finest group that gives 6 to 24 columns. */
export function defaultGroup(range: Range): Group {
  const fits = GROUPS.find(({ id }) => {
    const n = columnCount(range, id);
    return n >= 6 && n <= 24;
  });
  if (fits) return fits.id;
  // Too short for 6 columns, or too long for 24.
  return groupAllowed(range, 'day') ? 'day' : 'year';
}

/** The picked group, or the default when the range does not allow it. */
export function effectiveGroup(range: Range, picked: Group | null): Group {
  return picked && groupAllowed(range, picked) ? picked : defaultGroup(range);
}

function isoWeek(day: Day): number {
  // The week belongs to the year of its Thursday.
  const thursday = addDays(day, 3 - ((toUtc(day).getUTCDay() + 6) % 7));
  const firstDay = makeDay(parts(thursday).y, 0, 1);
  return Math.floor(dayCount({ from: firstDay, to: thursday }) / 7 + 6 / 7);
}

/** Axis label of one column. */
export function columnLabel(from: Day, group: Group, index: number, count: number): string {
  const { y, m } = parts(from);
  const year = `'${String(y).slice(2)}`;
  switch (group) {
    case 'day':
    case '3d':
      return dayLabel(from);
    case 'week':
      return `W${isoWeek(from)}`;
    case 'month':
      return count > 12 || m === 0 || index === 0 ? `${MONTHS[m]} ${year}` : MONTHS[m]!;
    case 'quarter':
      return `Q${Math.floor(m / 3) + 1} ${year}`;
    case 'year':
      return String(y);
  }
}

/** Cells of a month grid that starts on Monday; null cells are blank. */
export function monthCells(year: number, month: number): (Day | null)[] {
  const first = makeDay(year, month, 1);
  const lead = (toUtc(first).getUTCDay() + 6) % 7;
  const days = parts(makeDay(year, month + 1, 0)).d;
  return [
    ...Array.from({ length: lead }, () => null),
    ...Array.from({ length: days }, (_, i) => makeDay(year, month, i + 1)),
  ];
}
