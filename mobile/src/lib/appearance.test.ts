import assert from 'node:assert/strict';
import test from 'node:test';
import { parseAppearance, SPRINGS, TEXT_SCALES, type Appearance } from './appearance.ts';

const DEFAULTS: Appearance = { mode: 'system', colors: 'phone', text: 2, font: 'app', motion: 'lively', header: 'large' };

test('keeps what the person chose', () => {
  const chosen: Appearance = { mode: 'light', colors: '#2086ff', text: 5, font: 'phone', motion: 'calm', header: 'small' };
  assert.deepEqual(parseAppearance(JSON.stringify(chosen), DEFAULTS), chosen);
  assert.deepEqual(parseAppearance('{"colors":"bots"}', DEFAULTS), { ...DEFAULTS, colors: 'bots' });
});

test('replaces anything unknown with the default', () => {
  for (const saved of [null, '', 'null', '7', 'not json', '{"mode":"blue","colors":"red","text":99,"font":1,"extra":true}', '{"text":-1}', '{"text":1.5}']) {
    assert.deepEqual(parseAppearance(saved, DEFAULTS), DEFAULTS);
  }
});

test('text sizes grow and the default is the normal size', () => {
  assert.deepEqual([...TEXT_SCALES].sort((a, b) => a - b), TEXT_SCALES);
  assert.equal(TEXT_SCALES[DEFAULTS.text], 1);
});

test('only the lively springs overshoot visibly', () => {
  const ratio = ({ damping, stiffness }: { damping: number; stiffness: number }) => damping / (2 * Math.sqrt(stiffness));
  assert.ok(ratio(SPRINGS.lively.fast) < 0.7);
  for (const spring of Object.values(SPRINGS.calm)) assert.ok(ratio(spring) > 0.85);
});
