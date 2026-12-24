import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  type Group, columnCount, columnLabel, defaultGroup, defaultRange, effectiveGroup,
  groupAllowed, monthCells, presets, rangeLabel,
} from './interval.ts';

// The day after the last day of the data in the UI design.
const NOW = '2026-12-01';

test('presets', () => {
  const ranges = (now: string) =>
    Object.fromEntries(presets(now).map((p) => [p.id, `${p.from} ${p.to}`]));
  assert.deepEqual(ranges(NOW), {
    '7d': '2026-11-24 2026-11-30',
    '30d': '2026-11-01 2026-11-30',
    '90d': '2026-09-02 2026-11-30',
    ytd: '2026-01-01 2026-12-01',
    '2y': '2025-01-01 2026-12-01',
  });
  assert.equal(ranges('2027-01-05')['7d'], '2026-12-29 2027-01-04');
  assert.equal(ranges('2027-01-05').ytd, '2027-01-01 2027-01-05');
  assert.equal(ranges('2027-01-05')['2y'], '2025-02-01 2027-01-05');
  assert.deepEqual(defaultRange(NOW), { from: '2026-11-01', to: '2026-11-30' });
});

test('presets get the default groups of the UI design', () => {
  const groups = presets(NOW).map((p) => `${defaultGroup(p)} ${columnCount(p, defaultGroup(p))}`);
  // The design counts 13 weeks in 90 days, but these days touch 14 calendar weeks.
  assert.deepEqual(groups, ['day 7', '3d 10', 'week 14', 'month 12', 'month 24']);
});

test('columns are the periods a range touches', () => {
  const count = (from: string, to: string, group: Group) => columnCount({ from, to }, group);
  // Same cases as the tests of the server.
  assert.equal(count('2026-11-01', '2026-11-10', 'week'), 3);
  assert.equal(count('2026-11-01', '2026-11-07', '3d'), 3);
  assert.equal(count('2025-12-15', '2026-02-03', 'month'), 3);
  assert.equal(count('2025-11-30', '2026-04-01', 'quarter'), 3);
  assert.equal(count('2025-11-30', '2026-04-01', 'year'), 2);
});

test('groups outside the limits fall back to the default', () => {
  const month = { from: '2026-11-01', to: '2026-11-30' };
  assert.equal(effectiveGroup(month, 'day'), 'day');
  assert.equal(effectiveGroup(month, 'year'), '3d');
  const day = { from: '2026-11-01', to: '2026-11-01' };
  assert.equal(defaultGroup(day), 'day');
  assert.equal(groupAllowed({ from: '2026-01-01', to: '2026-12-31' }, 'day'), false);
});

test('every default is allowed, whatever the length', () => {
  for (let days = 1; days < 9000; days += 1) {
    const to = new Date(Date.UTC(2002, 0, days)).toISOString().slice(0, 10);
    const range = { from: '2002-01-01', to };
    assert.ok(groupAllowed(range, defaultGroup(range)), `${days} days: ${defaultGroup(range)}`);
  }
});

test('labels', () => {
  assert.equal(rangeLabel({ from: '2026-11-01', to: '2026-11-30' }), 'Nov 1 – Nov 30, 2026');
  assert.equal(rangeLabel({ from: '2025-12-01', to: '2026-11-30' }), 'Dec 1, 2025 – Nov 30, 2026');
  assert.equal(columnLabel('2026-11-23', 'week', 0, 9), 'W48');
  assert.equal(columnLabel('2027-01-01', 'week', 0, 9), 'W53');
  assert.equal(columnLabel('2026-12-28', 'week', 0, 9), 'W53');
  assert.equal(columnLabel('2027-01-04', 'week', 0, 9), 'W1');
  assert.equal(columnLabel('2026-01-01', 'month', 3, 12), "Jan '26");
  assert.equal(columnLabel('2026-02-01', 'month', 3, 12), 'Feb');
  assert.equal(columnLabel('2026-10-01', 'quarter', 3, 12), "Q4 '26");
});

test('month grid starts on Monday', () => {
  const cells = monthCells(2026, 10);
  assert.equal(cells.indexOf('2026-11-01'), 6);
  assert.equal(cells.at(-1), '2026-11-30');
});
