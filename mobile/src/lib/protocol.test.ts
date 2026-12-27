import assert from 'node:assert/strict';
import { test } from 'node:test';
import { LineReader, activity, applyEvent, blocks, onlyEmoji, pairingLink, plain, serverUrl, spans, splitQuote, toLine, together, withQuote } from './protocol.ts';
import { nextRun, ranAt, repeats, routineState } from './routine.ts';
import { shortTime } from './time.ts';
import type { Message, Routine, StreamEvent } from './types.ts';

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

test('previews have no formatting', () => {
  assert.equal(plain('**Hotovo**\n\n- `a` b\n2. c'), 'Hotovo\n• a b\n2. c');
  assert.equal(plain(' \n'), '');
});

test('routine schedules', () => {
  const now = new Date(2026, 11, 25, 4);
  const text = (schedule: Partial<Routine['spec']['schedule']>) =>
    repeats({ title: '', prompt: '', schedule: { timezone: 'Europe/Prague', start: '2026-12-25', times: ['08:00'], repeat: 'daily', ...schedule } }, now);
  assert.equal(text({ times: ['08:00', '12:30', '18:00'] }), 'Every day at 08:00, 12:30 and 18:00');
  assert.equal(text({ repeat: 'weekly', weekdays: [4, 1] }), 'Every Monday and Thursday at 08:00');
  assert.equal(text({ repeat: 'weekly', weekdays: [1, 3, 7] }), 'Every Mon, Wed and Sun at 08:00');
  assert.equal(text({ repeat: 'weekly', weekdays: [1, 2, 3, 4, 5] }), 'Every weekday at 08:00');
  assert.equal(text({ repeat: 'weekly', weekdays: [] }), 'Every week at 08:00');
  assert.equal(text({ repeat: 'monthly' }), 'Every month on the 25th at 08:00');
  assert.equal(text({ repeat: 'monthly', start: '2026-12-22' }), 'Every month on the 22nd at 08:00');
  assert.equal(text({ repeat: 'monthly', start: '2026-12-11' }), 'Every month on the 11th at 08:00');
  assert.equal(text({ repeat: 'once', until: '2026-12-31' }), 'Once on 25 December at 08:00');
  assert.equal(text({ until: '2027-01-31' }), 'Every day at 08:00, until 31 January 2027');
});

test('when a routine runs', () => {
  const now = new Date(2026, 11, 25, 23, 30);
  const routine = (next: string | null, rest = {}) =>
    ({ next, paused: false, queued: false, spec: { schedule: { timezone: 'Europe/Prague' } }, ...rest }) as Routine;
  const next = (value: string | null, zone = 'Europe/Prague') => nextRun(routine(value), now, zone);
  assert.equal(next('2026-12-25 23:45 CET'), 'Today at 23:45');
  assert.equal(next('2026-12-26 08:00 CET'), 'Tomorrow at 08:00');
  assert.equal(next('2026-12-28 08:00 CET'), 'Monday at 08:00');
  assert.equal(next('2027-01-01 08:00 CET'), '1 January 2027 at 08:00');
  assert.equal(next('2026-12-26 08:00 CET', 'Asia/Tokyo'), 'Tomorrow at 08:00 CET');
  assert.equal(next(null), null);
  assert.equal(ranAt(new Date(2026, 11, 24, 8, 5).getTime() / 1000, now), 'Yesterday at 08:05');
  assert.equal(ranAt(new Date(2026, 11, 21, 8, 0).getTime() / 1000, now), '21 December at 08:00');
  assert.equal(routineState(routine('x', { status: 'running', paused: true })), 'running');
  assert.equal(routineState(routine('x', { status: 'done', paused: 1 })), 'paused');
  assert.equal(routineState(routine('x', { status: 'failed' })), 'active');
  assert.equal(routineState(routine(null)), 'finished');
});

test('messages of a group', () => {
  const line = (rest: Partial<Line> = {}): Line =>
    ({ key: '1', seq: 1, role: 'user', content: 'x', created_at: 1000, reactions: [], images: [], tools: [], ...rest });
  assert.equal(together(line(), line({ created_at: 1060 })), true);
  assert.equal(together(line(), line({ role: 'assistant' })), false);
  assert.equal(together(line({ author: 'Petr' }), line({ author: 'Eva' })), false);
  assert.equal(together(line(), line({ created_at: 9000 })), false);
  assert.equal(together(line({ reactions: ['👍'] }), line()), false);
  assert.equal(together(line(), line({ content: '🎉' })), false);
  assert.equal(together(undefined, line()), false);
});

test('messages shown large', () => {
  for (const text of ['🎉', '👍🏽', '👨‍👩‍👧 ❤️']) assert.equal(onlyEmoji(text), true, text);
  for (const text of ['', 'NICE', 'OK!', '12', '🎉🎉🎉🎉', 'Super 🎉', '2026!', '->']) assert.equal(onlyEmoji(text), false, text);
});

test('a reply quotes the message like the desktop app', () => {
  const sent = withQuote('**Dva** plány:\n\n- první\n- druhý', 'Ten druhý.\n\nDíky');
  assert.equal(sent, '> Dva plány: • první • druhý\n\nTen druhý.\n\nDíky');
  assert.deepEqual(splitQuote(sent), { quote: 'Dva plány: • první • druhý', text: 'Ten druhý.\n\nDíky' });
  // A reply to a reply quotes only what was added, and a photo can be the whole answer.
  assert.equal(withQuote(sent, 'ok'), '> Ten druhý. Díky\n\nok');
  assert.deepEqual(splitQuote(withQuote('ahoj', '')), { quote: 'ahoj', text: '' });
  assert.equal(withQuote('  ', 'ok'), 'ok');
  assert.equal([...splitQuote(withQuote('🎉'.repeat(300), 'ok')).quote!].length, 221);
  for (const text of ['ahoj', '> jen citát', '>bez mezery\n\nx', 'a\n> b\n\nc']) assert.deepEqual(splitQuote(text), { quote: null, text });
});

test('a Vault form is the same when streamed and reopened', () => {
  const request = { connector: 'Vault', tool: 'request_password', summary: 'Staging', ok: true };
  const live = applyEvent(toLine(empty), { type: 'tool.completed', ...request });
  const saved = toLine({ ...empty, tool_results: [request] });
  assert.deepEqual(live.tools, saved.tools);
  assert.equal(saved.content, '');
  assert.equal(saved.tools[0].done, true);
});
