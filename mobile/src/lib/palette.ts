import { inkOn, isGray, mix, type Tones } from './color';

export const SEED: string | undefined = undefined;

export const palette = {
  bg: '#000000',
  bar: '#000000',
  card: '#1c1c1e',
  cardPressed: '#2c2c2e',
  recessed: '#1c1c1e',
  raised: '#2c2c2e',
  selected: '#3a3a3c',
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
};

/** iOS keeps neutral surfaces, so that the glass stands out. Only the messages are colored. */
export function makeTones(color: string): Tones {
  return {
    top: palette.bg,
    deep: isGray(color) ? palette.selected : mix(palette.card, color, 0.36),
    panel: palette.bg,
    card: palette.card,
    text: palette.text,
    secondary: palette.secondary,
    bubble: palette.card,
    onBubble: palette.text,
    mine: color,
    onMine: inkOn(color),
  };
}
