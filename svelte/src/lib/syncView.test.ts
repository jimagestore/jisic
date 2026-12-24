import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { AppMeta, CrawlProgress, SyncProgress } from './api.ts';
import { type Extra, crawlView, syncView } from './syncView.ts';

const at = (h: number, m: number) => new Date(2026, 10, 2, h, m).toISOString();
const app = {
  sync: { events_at: at(8, 0), shops_at: at(8, 5) },
  sync_error: null,
} as AppMeta;
const idle: SyncProgress = {
  state: 'idle', step: null, new_events: 0, shops_done: 0, shops_total: 0,
  backfill_to: null, started_at: null, finished_at: null, next_refresh_at: null, error: null,
};
const none: Extra = { failure: '', noNewsAt: null, waitUntil: null };
const show = (p: Partial<SyncProgress>, extra: Partial<Extra> = {}) => {
  const v = syncView(app, { ...idle, ...p }, { ...none, ...extra });
  return [v.page.text, v.page.percent, v.button, v.disabled, v.side.text, v.side.detail];
};
const TIMES = 'Partner API 08:00 · Store-info 08:05';
const SYNCED = 'Synced · Nov 2, 2026';

test('idle, and work between syncs', () => {
  assert.deepEqual(show({}), [SYNCED, null, 'Refresh data', false, SYNCED, TIMES]);
  assert.equal(show({ backfill_to: '2024-03-01' })[4], 'Getting history · back to Mar 2024');
  assert.equal(show({ shops_done: 50, shops_total: 180 })[4], 'Getting emails · 50/180');
});

test('queued and running', () => {
  assert.deepEqual(show({ state: 'queued' }), [
    'Waiting…', null, 'Refresh data', true, 'Waiting…', 'Refresh queued',
  ]);
  assert.equal(
    show({ state: 'queued', backfill_to: '2024-03-01' })[0],
    'Waiting… · history back to Mar 2024',
  );
  assert.deepEqual(show({ state: 'running', step: 'events', new_events: 124 }), [
    'Getting events · 124 new', null, 'Refreshing…', true,
    'Getting events · 124 new', 'Partner API',
  ]);
  const emails = show({ state: 'running', step: 'emails', shops_done: 50, shops_total: 180 });
  assert.deepEqual(emails.slice(0, 2), ['Getting emails · 50/180', 28]);
  assert.equal(show({ state: 'running', step: 'updating' })[0], 'Updating…');
});

test('after a sync', () => {
  assert.deepEqual(show({ state: 'done' }, { noNewsAt: at(8, 12) }), [
    'No new data · 08:12', null, 'Refresh data', false, SYNCED, 'No new data',
  ]);
  assert.deepEqual(show({ state: 'done' }, { waitUntil: at(8, 13) }).slice(0, 4), [
    'Synced 08:05 · refresh again at 08:13', null, 'Refresh data', true,
  ]);
  // Nothing new, and it is too soon to ask again.
  assert.deepEqual(show({ state: 'done' }, { noNewsAt: at(8, 12), waitUntil: at(8, 13) }).slice(0, 4), [
    'No new data · 08:12', null, 'Refresh data', true,
  ]);
  assert.deepEqual(show({ state: 'error', error: 'no answer' }), [
    'Refresh failed: no answer', null, 'Retry', false, 'Sync failed · no answer', TIMES,
  ]);
  assert.equal(show({}, { failure: 'Cannot reach the server.' })[2], 'Retry');
});

test('short texts for narrow pages', () => {
  const short = (p: Partial<SyncProgress>, extra: Partial<Extra> = {}) =>
    syncView(app, { ...idle, ...p }, { ...none, ...extra }).page.short;
  assert.equal(short({}), 'Synced');
  assert.equal(short({ state: 'queued', backfill_to: '2024-03-01' }), 'Waiting…');
  assert.equal(short({ state: 'running', step: 'events', new_events: 124 }), 'Getting events');
  assert.equal(short({ state: 'done' }, { noNewsAt: at(8, 12) }), 'No new data');
  assert.equal(short({ state: 'done' }, { waitUntil: at(8, 13) }), 'Synced 08:05');
  assert.equal(short({ state: 'error', error: 'no answer · 401' }), 'Refresh failed');
});

const crawl: CrawlProgress = {
  state: 'idle', handle: null, name: null, app_index: 0, app_total: 0, page: 0, page_total: null,
  started_at: null, finished_at: null, next_refresh_at: null, errors: [],
};
const crawled = { ...app, reviews: { crawled_at: at(7, 30), list_note: null, error: null } };
const showCrawl = (p: Partial<CrawlProgress>, extra: Partial<Extra> = {}) => {
  const v = crawlView(crawled, { ...crawl, ...p }, { ...none, ...extra });
  return [v.page.text, v.page.short, v.button, v.disabled];
};

test('crawl of reviews', () => {
  assert.deepEqual(showCrawl({}), ['Crawled · Nov 2, 2026', 'Crawled', 'Refresh data', false]);
  assert.deepEqual(showCrawl({ state: 'queued' }), ['Waiting…', 'Waiting…', 'Refresh data', true]);
  const running = { state: 'running', app_index: 1, app_total: 4, page: 12 } as const;
  assert.deepEqual(showCrawl({ ...running, page_total: 45 }), [
    'App 1/4 · Page 12/45', 'App 1/4', 'Refreshing…', true,
  ]);
  // A quick read does not know where it stops.
  assert.equal(showCrawl({ ...running, app_index: 2 })[0], 'App 2/4');
  assert.deepEqual(showCrawl({}, { waitUntil: at(7, 40) }), [
    'Crawled 07:30 · refresh again at 07:40', 'Crawled 07:30', 'Refresh data', true,
  ]);
});

test('a crawl that failed', () => {
  const missing = { handle: 'gone', message: 'page not found (404)' };
  assert.deepEqual(showCrawl({ state: 'error', errors: [missing] }), [
    'Refresh failed · gone: page not found (404)', 'Refresh failed', 'Retry', false,
  ]);
  const both = showCrawl({ state: 'error', errors: [missing, missing] }, { waitUntil: at(7, 40) });
  assert.equal(both[0], 'Refresh failed · gone: page not found (404) (+1 more)');
  // Refused by the App Store: even Retry has to wait.
  assert.equal(both[3], true);
});
