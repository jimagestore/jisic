import assert from 'node:assert/strict';
import { test } from 'node:test';
import { emptyConfig, newRow, parsePrice, readConfig, toHandle, toUnit } from './config.ts';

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
  assert.deepEqual(config.reviews, emptyConfig().reviews);
  assert.throws(() => readConfig('[]'));
  assert.throws(() => readConfig('{"pricing":{"subscriptions":1}}'));
});

test('handles come out of App Store links', () => {
  // Same cases as the tests of the server.
  assert.equal(toHandle(' https://apps.shopify.com/my-app/reviews?page=2 '), 'my-app');
  assert.equal(toHandle('apps.shopify.com/my-app#top'), 'my-app');
  assert.equal(toHandle(' my-app '), 'my-app');
});
