// What the Refresh button and the Sync block of the sidebar say.
import type { AppMeta, SyncProgress } from './api.ts';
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

export interface SyncView {
  page: Line;
  button: string;
  disabled: boolean;
  side: Line & { detail: string };
}

/** What only this browser knows. Times are ISO texts. */
export interface Extra {
  /** The refresh request itself failed. */
  failure: string;
  /** A sync ended without any change in the numbers. */
  noNewsAt: string | null;
  /** The server refuses a refresh until then. */
  waitUntil: string | null;
}

export const isBusy = (p: SyncProgress) => p.state === 'queued' || p.state === 'running';

const later = (a: string | null, b: string | null) => (a && b ? (a > b ? a : b) : (a ?? b));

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

  const line = (text: string, tone: Tone, percent: number | null = null): Line => ({
    text,
    short: text.split(tone === 'bad' ? ':' : ' · ')[0]!,
    tone,
    percent,
  });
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
  if (extra.waitUntil) {
    const since = last ? `Synced ${clock(last)} · ` : '';
    return {
      page: line(`${since}refresh again at ${clock(extra.waitUntil)}`, 'muted'),
      button: 'Refresh data',
      disabled: true,
      side,
    };
  }
  return {
    page: extra.noNewsAt
      ? line(`No new data · ${clock(extra.noNewsAt)}`, 'ok')
      : line(synced, 'muted'),
    button: 'Refresh data',
    disabled: false,
    side,
  };
}
