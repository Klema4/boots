import type { Appearance } from './appearance';
import { inkOn, isGray, mix, type Palette, type Theme } from './color';

export const DEFAULTS: Appearance = { mode: 'system', colors: 'bots', text: 2, font: 'phone', motion: 'lively', header: 'large' };
export const PHONE_COLORS = false;
export const phoneColors = () => '';

const DARK: Theme = {
  bg: '#000000',
  sheet: '#000000',
  card: '#1c1c1e',
  cardPressed: '#2c2c2e',
  recessed: '#1c1c1e',
  raised: '#2c2c2e',
  selected: '#3a3a3c',
  onSelected: '#f5f5f5',
  border: '#2c2c2e',
  borderStrong: '#48484a',
  text: '#f5f5f5',
  secondary: '#aeaeb2',
  muted: '#98989f',
  code: '#c7c7cc',
  codeBg: '#111112',
  accent: '#ff9310',
  onAccent: '#111111',
  red: '#ff6961',
  green: '#34d399',
  blue: '#6eafff',
};

const LIGHT: Theme = {
  bg: '#f2f2f7',
  sheet: '#f2f2f7',
  card: '#ffffff',
  cardPressed: '#e5e5ea',
  recessed: '#ffffff',
  raised: '#e9e9ee',
  selected: '#d8d8de',
  onSelected: '#111113',
  border: '#dcdce1',
  borderStrong: '#c6c6c8',
  text: '#111113',
  secondary: '#5b5b62',
  muted: '#74747c',
  code: '#3a3a3f',
  codeBg: '#f7f7fa',
  accent: '#c25e00',
  onAccent: '#ffffff',
  red: '#c9252d',
  green: '#0b7a55',
  blue: '#0a5fd0',
};

/** iOS keeps neutral surfaces, so that the glass stands out. Only the messages are colored. */
export function makePalette(colors: Appearance['colors'], dark: boolean): Palette {
  const own = colors.startsWith('#') ? colors : undefined;
  const base = dark ? DARK : LIGHT;
  const theme = own ? { ...base, accent: own, onAccent: inkOn(own) } : base;
  return {
    seed: undefined,
    theme,
    tones: (bot) => {
      const color = own ?? bot;
      // Chats have the plain background of Messages.
      const back = dark ? theme.bg : '#ffffff';
      return {
        top: back,
        deep: isGray(color) ? theme.selected : mix(theme.card, color, dark ? 0.36 : 0.22),
        panel: back,
        card: theme.card,
        text: theme.text,
        secondary: theme.secondary,
        bubble: dark ? theme.card : theme.raised,
        onBubble: theme.text,
        mine: color,
        onMine: inkOn(color),
      };
    },
  };
}
