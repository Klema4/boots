const channels = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

function luminance(hex: string) {
  const [r, g, b] = channels(hex).map((value) => {
    const c = value / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export const isDark = (hex: string) => luminance(hex) < 0.1;
export const isLight = (hex: string) => luminance(hex) > 0.45;
/** Two colors that are hard to tell apart. */
export const blends = (a: string, b: string) => {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (high + 0.05) / (low + 0.05) < 1.3;
};

/** Readable text on a colored surface. */
export const inkOn = (hex: string) => (luminance(hex) > 0.3 ? '#111111' : '#fafafa');

/** White, black and everything between. No palette can be made from these. */
export const isGray = (hex: string) => Math.max(...channels(hex)) - Math.min(...channels(hex)) < 24;

/** `amount` of the second color in the first one. */
export function mix(a: string, b: string, amount: number) {
  const to = channels(b);
  return `#${channels(a).map((c, i) => Math.round(c + (to[i] - c) * amount).toString(16).padStart(2, '0')).join('')}`;
}

/** The colors of a chat or a card that belongs to one bot. */
export type Tones = {
  /** Behind the bot's name and the message field. */
  top: string;
  /** Shapes and buttons on `top` and on `card`. */
  deep: string;
  /** Behind the messages. */
  panel: string;
  card: string;
  text: string;
  secondary: string;
  bubble: string;
  onBubble: string;
  mine: string;
  onMine: string;
};

export type Theme = Record<
  | 'bg' | 'sheet' | 'card' | 'cardPressed' | 'recessed' | 'raised' | 'selected' | 'onSelected' | 'border' | 'borderStrong'
  | 'text' | 'secondary' | 'muted' | 'code' | 'codeBg' | 'accent' | 'onAccent' | 'red' | 'green' | 'blue',
  string
>;

export type Palette = {
  /** The colors of the phone for controls drawn by the system, when it does not find them itself. */
  native?: Record<string, string>;
  /** For Compose. Without it, Compose uses the colors of the phone too. */
  seed: string | undefined;
  theme: Theme;
  tones: (botColor: string) => Tones;
};
