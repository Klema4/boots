import { inkOn, isDark, type Tones } from './color';
import { makeTones, palette, SEED } from './palette';
import type { Bot } from './types';

export { inkOn, SEED, type Tones };

export const theme = { ...palette, green: '#34d399', blue: '#6eafff' };

// The same order as in the desktop app, for bots without a color of their own.
const PALETTE = ['#ff9310', '#2086ff', '#10c96f', '#ec3589', '#11bca6', '#9353f8'];

export function botColor(bot: Pick<Bot, 'accent_color'> | undefined, index = 0) {
  const own = bot?.accent_color;
  return own && /^#[0-9a-f]{6}$/i.test(own) ? own : PALETTE[Math.max(index, 0) % PALETTE.length];
}

const made = new Map<string, Tones>();

/** The palette of one bot. The result is kept, so it can be compared by reference. */
export function tones(color: string): Tones {
  let found = made.get(color);
  if (!found) made.set(color, (found = makeTones(color)));
  return found;
}

/** The bot's color when used for text and icons on the dark background. */
export const tint = (hex: string) => (isDark(hex) ? theme.secondary : hex);
