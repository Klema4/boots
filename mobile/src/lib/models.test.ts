import assert from 'node:assert/strict';
import test from 'node:test';
import { needsProvider, storedChoice, canSaveModelKey, acceptsModelId, validModelId, matchingModels, matchingProviders, routeError, routeName, type ChatRoute, type Providers } from './models.ts';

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

test('phone connections use only offered APIs and keep desktop sign-ins separate', () => {
  const api = ['groq', 'kilo-free', 'anthropic', 'openrouter', 'gemini', 'openai']
    .map((id) => ({ id, name: id, hint: '', custom: false }));
  const ids = (q: string) => matchingProviders(api, q).map((p) => p.id);
  assert.deepEqual(ids(''), ['openrouter', 'openai', 'anthropic', 'gemini', 'kilo-free', 'groq']);
  assert.equal(api[0].id, 'groq');
  assert.deepEqual(ids('Open Router'), ['openrouter']);
  assert.deepEqual(ids('CLAUDE api'), ['anthropic']);
  assert.deepEqual(ids('no key'), ['kilo-free']);
  for (const q of ['Codex', 'Claude Code', 'Antigravity', 'deepseek']) assert.deepEqual(ids(q), []);
  assert.deepEqual(matchingProviders([], ''), []);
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

test('provider names stay attached to the right account and route', () => {
  const personal: ChatRoute = { source: 'personal', key_id: 'p', model: 'chat-1' };
  const providers: Providers = {
    ...info,
    api: [{ id: 'kilo', name: 'Kilo Gateway', hint: '', custom: false }],
    keys: [...info.keys, { id: 'p', label: 'Work', provider: 'kilo' }],
  };
  assert.equal(routeName(personal, providers), 'Kilo Gateway · Work · chat-1');
  assert.match(routeError(personal, 422)!, /refresh/);
  for (const provider of ['OpenCode', 'Copilot', 'LmStudio', 'Ollama'] as const) {
    assert.match(routeName({ source: 'desktop', provider }, { ...info, desktop: [provider] }), / · Computer$/);
  }
});

test('API keys require HTTPS or the current device', () => {
  assert.ok(canSaveModelKey('https://boots.example.com'));
  assert.ok(canSaveModelKey('http://127.0.0.1:8080'));
  assert.ok(canSaveModelKey('http://[::1]:8080'));
  for (const host of ['http://192.168.1.1', 'http://localhost.example', 'https://user:pass@other.example', 'invalid']) {
    assert.equal(canSaveModelKey(host), false);
  }
});

test('manual IDs never mix subscription and metered catalogs', () => {
  for (const id of ['cline-pass', 'kilo-free', 'opencode', 'opencode-go', 'commandcode', 'openrouter']) {
    assert.equal(acceptsModelId(id), false);
  }
  assert.equal(acceptsModelId('custom'), true);
  assert.equal(validModelId('vendor/model-1.0:free'), true);
  for (const id of ['', 'a?key=oops', 'model\ninstructions', 'x'.repeat(201)]) {
    assert.equal(validModelId(id), false);
  }
});

test('private choices survive a restart and an explicit default wins over the last provider', () => {
  const choice: ChatRoute = { source: 'personal', key_id: 'key-1', model: 'small/one' };
  const last = JSON.stringify(choice);
  assert.deepEqual(storedChoice(null, last), choice);
  assert.equal(storedChoice('null', last), undefined);
  assert.deepEqual(storedChoice(last, null), choice);
  const offline = { ...info, server: false };
  assert.equal(needsProvider(choice, offline), false);
  assert.equal(needsProvider(choice, { ...offline, keys: [] }), true);
  assert.equal(needsProvider(undefined, offline), true);
  assert.equal(routeName({ source: 'server', model: 'old' }, offline), 'Choose a provider');
  assert.match(routeError(undefined, 503)!, /add or select/);
});
