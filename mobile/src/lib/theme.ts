import { palette, SEED } from './palette';
import type { Bot } from './types';

export { SEED };

export const theme = { ...palette, green: '#34d399', blue: '#6eafff' };

// The same order as in the desktop app, for bots without a color of their own.
const PALETTE = ['#ff9310', '#2086ff', '#10c96f', '#ec3589', '#11bca6', '#9353f8'];

export function botColor(bot: Pick<Bot, 'accent_color'> | undefined, index = 0) {
  const own = bot?.accent_color;
  return own && /^#[0-9a-f]{6}$/i.test(own) ? own : PALETTE[Math.max(index, 0) % PALETTE.length];
}

function luminance(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** Readable text on a colored surface. */
export function inkOn(hex: string) {
  return luminance(hex) > 0.3 ? '#111111' : '#fafafa';
}

/** The bot's color when used for text and icons on the dark background. */
export function tint(hex: string) {
  return luminance(hex) < 0.1 ? theme.secondary : hex;
}
