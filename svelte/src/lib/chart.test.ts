import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { ReviewSeriesAnswer, Stats } from './api.ts';
import { niceMax, packGroups, reviewSeries, scaleOf } from './chart.ts';

const stats = (one_time: number, one_time_by_pack: number[]) =>
  ({ one_time, one_time_by_pack }) as Stats;
const packs = (n: number) => Array.from({ length: n }, (_, i) => ({ code: `${i}`, name: `P${i}` }));

test('round axis limits', () => {
  assert.deepEqual([0, 2, 3, 11, 21, 26, 51, 100].map(niceMax), [2, 2, 5, 20, 25, 50, 100, 100]);
  assert.deepEqual(scaleOf([3, 9]).ticks, [10, 5, 0]);
  assert.deepEqual(scaleOf([-3, 9]).ticks, [10, 0, -5]);
  assert.deepEqual(scaleOf([]).ticks, [2, 1, 0]);
});

test('up to 10 packs have their own color, more are merged', () => {
  assert.equal(packGroups(packs(10), []).length, 10);
  const groups = packGroups(packs(12), []);
  assert.equal(groups.length, 10);
  assert.equal(groups[9]!.name, 'Other (3 packs)');
  assert.equal(groups[9]!.value(stats(9, [1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3, 4])), 9);
});

test('purchases without a pack are shown', () => {
  const s = stats(5, [1, 2]);
  assert.equal(packGroups(packs(2), [stats(3, [1, 2])]).length, 2);
  assert.equal(packGroups(packs(2), [s])[2]!.value(s), 2);
});

test('our own app stands out in the chart of reviews', () => {
  const app = (name: string, own: boolean) => ({ handle: name, name, own, new: [1, 2] });
  const apps = [app('own', true), app('a', false), app('b', false), app('c', false)];
  const series = reviewSeries({ columns: [], apps } as ReviewSeriesAnswer);
  assert.deepEqual(series.map((s) => s.color), ['#9101ff', '#4e79a7', '#f28e2b', '#59a14f']);
  assert.deepEqual(series.map((s) => s.main), [true, false, false, false]);
});
