// What the Refresh buttons and the Sync block of the sidebar say.
import type { AppMeta, CrawlProgress, SyncProgress } from './api.ts';
import { clock, monthOf, when } from './format.ts';

export type Tone = 'muted' | 'busy' | 'ok' | 'bad';

interface Line {
  text: string;
  /** The part that fits on a narrow page. */
  short: string;
  tone: Tone;
  /** Null when the total is unknown. */
  percent: number | null;
}

/** The Refresh button and the text next to it. */
export interface RefreshView {
  page: Line;
  button: string;
  disabled: boolean;
}

export interface SyncView extends RefreshView {
  side: Line & { detail: string };
}

/** What only this browser knows. Times are ISO texts. */
export interface Extra {
  /** The refresh request itself failed. */
  failure: string;
  /** A sync ended without any change in the numbers. */
  noNewsAt: string | null;
  /** The server refuses a refresh until then. Null once that time is over. */
  waitUntil: string | null;
}

export const isBusy = (p: SyncProgress | CrawlProgress) =>
  p.state === 'queued' || p.state === 'running';

const later = (a: string | null, b: string | null) => (a && b ? (a > b ? a : b) : (a ?? b));

const line = (text: string, tone: Tone, percent: number | null = null): Line => ({
  text,
  short: text.split(/ · |: /)[0]!,
  tone,
  percent,
});

/** The text while a refresh is refused. `last`: when the last one ended. */
const waiting = (verb: string, last: string | null, until: string): Line =>
  last
    ? line(`${verb} ${clock(last)} · refresh again at ${clock(until)}`, 'muted')
    : line(`Refresh again at ${clock(until)}`, 'muted');

export function syncView(app: AppMeta, p: SyncProgress | null, extra: Extra): SyncView {
  const { events_at, shops_at } = app.sync;
  const last = events_at && later(events_at, shops_at);
  const times = [
    events_at && `Partner API ${clock(events_at)}`,
    shops_at && `Store-info ${clock(shops_at)}`,
  ];
  const detail = times.filter(Boolean).join(' · ');
  const synced = last ? `Synced · ${when(last)}` : 'Not synced yet';
  const history = p?.backfill_to ? monthOf(`${p.backfill_to}T00:00:00`) : '';
  const emails = p && p.shops_total > 0 ? `Getting emails · ${p.shops_done}/${p.shops_total}` : '';
  const emailPercent = emails ? Math.round((p!.shops_done / p!.shops_total) * 100) : null;

  /** Both places say the same. */
  const running = (text: string, source: string, percent: number | null = null): SyncView => ({
    page: line(text, 'busy', percent),
    button: 'Refreshing…',
    disabled: true,
    side: { ...line(text, 'busy', percent), detail: source },
  });

  if (p?.state === 'running') {
    if (p.step === 'emails') return running(emails || 'Getting emails', 'Store-info', emailPercent);
    if (p.step === 'updating') return running('Updating…', 'Recounting');
    return running(`Getting events · ${p.new_events} new`, 'Partner API');
  }
  if (p?.state === 'queued') {
    return {
      page: line(history ? `Waiting… · history back to ${history}` : 'Waiting…', 'busy'),
      button: 'Refresh data',
      disabled: true,
      side: history
        ? {
            ...line(`Getting history · back to ${history}`, 'busy'),
            detail: 'Refresh runs after this month',
          }
        : { ...line('Waiting…', 'busy'), detail: 'Refresh queued' },
    };
  }

  // Before the first progress message, the status of the app is all we have.
  const error = p ? p.error : app.sync_error;
  // Between syncs, history and emails go on in the background.
  const side = error
    ? { ...line(`Sync failed · ${error}`, 'bad'), detail }
    : history
      ? { ...line(`Getting history · back to ${history}`, 'busy'), detail }
      : emails
        ? { ...line(emails, 'busy', emailPercent), detail }
        : { ...line(synced, 'muted'), detail: extra.noNewsAt ? 'No new data' : detail };

  const problem = extra.failure || error;
  if (problem) {
    return {
      page: line(`Refresh failed: ${problem}`, 'bad'),
      button: 'Retry',
      disabled: false,
      side,
    };
  }
  const page = extra.noNewsAt
    ? line(`No new data · ${clock(extra.noNewsAt)}`, 'ok')
    : extra.waitUntil
      ? waiting('Synced', p?.finished_at ?? last, extra.waitUntil)
      : line(synced, 'muted');
  return { page, button: 'Refresh data', disabled: extra.waitUntil !== null, side };
}

export function crawlView(app: AppMeta, p: CrawlProgress | null, extra: Extra): RefreshView {
  const disabled = extra.waitUntil !== null;
  if (p?.state === 'running') {
    const place = `App ${p.app_index}/${p.app_total}`;
    const page = p.page_total
      ? line(`${place} · Page ${p.page}/${p.page_total}`, 'busy', (p.page / p.page_total) * 100)
      : line(place, 'busy');
    return { page, button: 'Refreshing…', disabled: true };
  }
  if (p?.state === 'queued') {
    return { page: line('Waiting…', 'busy'), button: 'Refresh data', disabled: true };
  }
  const errors = p?.errors.map((e) => `${e.handle}: ${e.message}`) ?? [];
  const problem = extra.failure || (p ? errors[0] : app.reviews?.error);
  if (problem) {
    const more = !extra.failure && errors.length > 1 ? ` (+${errors.length - 1} more)` : '';
    const page = line(`Refresh failed · ${problem}${more}`, 'bad');
    return { page, button: 'Retry', disabled };
  }
  const last = later(p?.finished_at ?? null, app.reviews?.crawled_at ?? null);
  const page = extra.waitUntil
    ? waiting('Crawled', last, extra.waitUntil)
    : line(last ? `Crawled · ${when(last)}` : 'Not crawled yet', 'muted');
  return { page, button: 'Refresh data', disabled };
}
