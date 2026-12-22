import assert from 'node:assert/strict';
import { test } from 'node:test';
import { emptyConfig, newRow, parsePrice, readConfig, toUnit } from './config.ts';

test('prices', () => {
  assert.deepEqual(['0', '7.99', ' 5 ', '', 'x', '-1', '1e3'].map(parsePrice), [
    0, 7.99, 5, null, null, null, null,
  ]);
});

test('a unit survives editing', () => {
  const unit = { code: 'pro', name: 'Pro', regex_pattern: ' pro\\b', price: 27.99, currency: 'USD' };
  assert.deepEqual(toUnit(newRow(unit)), unit);
});

test('import fills in what is missing and refuses other files', () => {
  const config = readConfig('{"name":"A","pricing":{"one_times":[]}}');
  assert.equal(config.name, 'A');
  assert.deepEqual(config.pricing, emptyConfig().pricing);
  assert.throws(() => readConfig('[]'));
  assert.throws(() => readConfig('{"pricing":{"subscriptions":1}}'));
});
