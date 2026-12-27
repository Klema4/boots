import assert from 'node:assert/strict';
import test from 'node:test';
import { matchingModels, routeError, routeName, type ChatRoute, type Providers } from './models.ts';

const info: Providers = {
  keys: [{ id: 'key-1', label: 'Work' }],
  server: true,
  allowed_models: ['small/one', 'small/two'],
  desktop: ['Codex', 'Claude'],
};

test('a personal model always shows where the charges go', () => {
  const personal: ChatRoute = { source: 'personal', key_id: 'key-1', model: 'small/one' };
  assert.equal(routeName(personal, info), 'Personal · Work · small/one');
  assert.equal(routeName(personal), 'Personal · small/one');
  assert.equal(routeName({ source: 'server', model: 'small/one' }), 'Server · small/one');
  assert.match(routeError(personal, 404)!, /unavailable/);
});

test('the model search keeps the allowed set and order', () => {
  assert.deepEqual(matchingModels(info.allowed_models, ''), info.allowed_models);
  assert.deepEqual(matchingModels(info.allowed_models, 'TWO small'), ['small/two']);
  assert.deepEqual(matchingModels(info.allowed_models, 'opus'), []);
});

test('a desktop request explains an unavailable computer or text-only provider', () => {
  const route: ChatRoute = { source: 'desktop', provider: 'Antigravity' };
  assert.match(routeError(route, 503)!, /offline/);
  assert.match(routeError(route, 422)!, /text only/);
  assert.equal(routeError(route, 401), undefined);
  assert.equal(routeName({source: 'desktop', provider: 'Claude'}), 'Claude Code · Computer');
  assert.equal(routeName(route, info), 'Antigravity · Computer offline');
  assert.equal(routeName(route, { ...info, desktop: ['Antigravity'] }), 'Antigravity · Computer');
});
