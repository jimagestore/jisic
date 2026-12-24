import assert from 'node:assert/strict';
import { test } from 'node:test';
import { changeText, since } from './format.ts';

test('change since the previous period', () => {
  assert.equal(changeText(412, 380), '8.4%');
  assert.equal(changeText(87, 78), '12%');
  assert.equal(changeText(1, 2), '50%');
  assert.equal(changeText(10, 9.1), '9.9%');
  assert.equal(changeText(3, 3), '0%');
  // No percentage of zero.
  assert.equal(changeText(1, 0), '+1');
  assert.equal(changeText(-2, 0), '−2');
  // Growth can be below zero.
  assert.equal(changeText(5, -10), '150%');
});

test('time since a day', () => {
  assert.equal(since('2026-11-27', '2026-11-30'), '3 days');
  assert.equal(since('2026-11-29', '2026-11-30'), '1 day');
  assert.equal(since('2026-10-31', '2026-11-30'), '30 days');
  assert.equal(since('2026-08-02', '2026-12-02'), '4 months');
  assert.equal(since('2025-12-15', '2026-12-24'), '12 months');
  assert.equal(since('2024-08-12', '2026-12-24'), '2 years');
});
