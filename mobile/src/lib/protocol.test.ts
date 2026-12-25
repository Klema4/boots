import assert from 'node:assert/strict';
import { test } from 'node:test';
import { activity, LineReader, applyEvent, blocks, pairingLink, serverUrl, spans, toLine } from './protocol.ts';
import { shortTime } from './time.ts';
import type { Message, StreamEvent } from './types.ts';

test('events survive any split of the stream', () => {
  const bytes = new TextEncoder().encode(
    '{"type":"text.delta","text":"Dobrý čaj 🫖"}\n\nnot json\n{"type":"turn.completed","continuation_token":"t"}',
  );
  for (const size of [1, 2, 3, 7, bytes.length]) {
    const reader = new LineReader();
    const events: StreamEvent[] = [];
    for (let i = 0; i < bytes.length; i += size) events.push(...reader.push(bytes.slice(i, i + size)));
    events.push(...reader.end());
    assert.deepEqual(events, [
      { type: 'text.delta', text: 'Dobrý čaj 🫖' },
      { type: 'turn.completed', continuation_token: 't' },
    ]);
  }
});

const empty: Message = {
  seq: 2, role: 'assistant', content: '', created_at: 1, reactions: [], images: [],
};

test('parallel calls of one tool finish in order', () => {
  const call = (type: string, summary: string, ok = true) => ({
    type, connector: 'GitHub', tool: 'search', summary, ok,
  });
  let line = toLine(empty);
  for (const event of [
    call('tool.started', 'a'),
    call('tool.started', 'b'),
    call('tool.completed', 'a done', false),
  ]) line = applyEvent(line, event);
  assert.deepEqual(
    line.tools.map((t) => [t.summary, t.done, t.ok]),
    [['a done', true, false], ['b', false, true]],
  );
  line = applyEvent(applyEvent(line, { type: 'text.delta', text: 'A' }), { type: 'text.delta', text: 'hoj' });
  assert.equal(line.content, 'Ahoj');
});

test('formatting', () => {
  assert.deepEqual(blocks('Ahoj\n**světe**\n\n- `kód` a\n2. dva\n```js\nlet a;\n\n- b\n```\nkonec'), [
    { kind: 'text', spans: [{ kind: 'text', text: 'Ahoj\n' }, { kind: 'bold', text: 'světe' }] },
    { kind: 'item', marker: '•', spans: [{ kind: 'code', text: 'kód' }, { kind: 'text', text: ' a' }] },
    { kind: 'item', marker: '2.', spans: [{ kind: 'text', text: 'dva' }] },
    { kind: 'code', text: 'let a;\n\n- b' },
    { kind: 'text', spans: [{ kind: 'text', text: 'konec' }] },
  ]);
  // A reply is formatted while it is still being written.
  assert.deepEqual(blocks('```\nunfinished'), [{ kind: 'code', text: 'unfinished' }]);
  assert.deepEqual(spans('Viz https://a.cz/x?y=1. A (https://b.cz).')[1], {
    kind: 'link', text: 'https://a.cz/x?y=1',
  });
  assert.deepEqual(spans('2 ** 3 `'), [{ kind: 'text', text: '2 ** 3 `' }]);
});

test('server addresses', () => {
  for (const [input, expected] of [
    ['192.168.1.20:8080', 'http://192.168.1.20:8080'],
    ['mac.local:8080/', 'http://mac.local:8080'],
    ['raspberry:8080', 'http://raspberry:8080'],
    [' boots.example.com ', 'https://boots.example.com'],
    ['HTTPS://Boots.Example.com/v1/info?x', 'https://boots.example.com'],
    ['http://[fe80::1]:8080', 'http://[fe80::1]:8080'],
    ['', null], ['ftp://a.cz', null], ['http://', null], ['http://a b', null],
    ['https://a.cz@evil.example', null],
  ] as const) assert.equal(serverUrl(input), expected, input);
});

test('pairing links', () => {
  assert.deepEqual(pairingLink('boots://pair?server=http%3A%2F%2F10.0.0.2%3A8080&code=ABCD-1234'), {
    server: 'http://10.0.0.2:8080', code: 'ABCD-1234',
  });
  assert.equal(pairingLink('boots://pair?server=&code=A'), null);
  assert.equal(pairingLink('https://example.com/pair?server=a.cz&code=A'), null);
});

test('what the bot is doing', () => {
  const tool = (type: string, summary: string) => ({ type, connector: 'Google Calendar', tool: 'list_events', summary, ok: true });
  let line = toLine(empty);
  assert.equal(activity(line, false), null);
  assert.equal(activity(toLine({ ...empty, role: 'user' }), true), 'Thinking…');
  assert.equal(activity(line, true), 'Thinking…');
  line = applyEvent(line, tool('tool.started', 'Reading the calendar'));
  assert.equal(activity(line, true), 'Reading the calendar');
  assert.equal(activity(applyEvent(toLine(empty), tool('tool.started', '')), true), 'Google Calendar · list events');
  line = applyEvent(applyEvent(line, tool('tool.completed', '3 events')), { type: 'text.delta', text: 'A' });
  assert.equal(activity(line, true), 'Writing…');
});

test('short times', () => {
  const now = new Date(2026, 11, 25, 0, 30);
  const at = (...date: [number, number, number, number]) => shortTime(new Date(...date).getTime() / 1000, now);
  assert.match(at(2026, 11, 25, 0), /12:00|0:00/);
  assert.equal(at(2026, 11, 24, 23), 'Yesterday');
  assert.equal(at(2026, 11, 19, 23), 'Saturday');
  assert.match(at(2026, 11, 18, 23), /18/);
});
