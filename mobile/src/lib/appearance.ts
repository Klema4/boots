/** What people can change about the look of the app. Saved on the phone only. */
export type Appearance = {
  mode: 'system' | 'light' | 'dark';
  /** The colors of the phone, a color for each bot, or one color for everything. */
  colors: 'phone' | 'bots' | (string & {});
  /** A position in TEXT_SCALES. The text size of the phone applies too. */
  text: number;
  /** The typeface of the app or the one of the phone. */
  font: 'app' | 'phone';
  motion: 'lively' | 'calm';
  /** The bot at the top of its chat. */
  header: 'large' | 'small';
};

export const TEXT_SCALES = [0.85, 0.92, 1, 1.1, 1.2, 1.35];

const OPTIONS: Partial<Record<keyof Appearance, readonly string[]>> = {
  mode: ['system', 'light', 'dark'],
  font: ['app', 'phone'],
  motion: ['lively', 'calm'],
  header: ['large', 'small'],
};

/** Ignores everything that a newer or older version of the app saved differently. */
export function parseAppearance(saved: string | null, defaults: Appearance): Appearance {
  let found: Record<string, unknown>;
  try {
    found = JSON.parse(saved ?? '{}') ?? {};
  } catch {
    return defaults;
  }
  const out: Record<string, unknown> = { ...defaults };
  for (const [key, options] of Object.entries(OPTIONS)) {
    if (options.includes(found[key] as string)) out[key] = found[key];
  }
  const { colors, text } = found;
  if (typeof colors === 'string' && /^(phone|bots|#[0-9a-f]{6})$/.test(colors)) out.colors = colors;
  if (Number.isInteger(text) && TEXT_SCALES[text as number]) out.text = text;
  return out as Appearance;
}

/** Springs as Material describes them, by how much they bounce and how fast they are. */
const spring = (ratio: number, stiffness: number) => ({ stiffness, damping: 2 * ratio * Math.sqrt(stiffness), mass: 1 });

/** The expressive and the standard motion scheme of Material 3. */
export const SPRINGS = {
  lively: { fast: spring(0.6, 800), normal: spring(0.8, 380), slow: spring(0.8, 200) },
  calm: { fast: spring(0.9, 1400), normal: spring(0.9, 700), slow: spring(0.9, 300) },
};
