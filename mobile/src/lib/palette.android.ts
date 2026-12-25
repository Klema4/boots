import { getMaterialColors, isDynamicColorAvailable } from '@expo/ui/jetpack-compose';
import { isGray, mix, type Tones } from './color';

// The rest of the app expects #rrggbb.
const hex = (color: string) => color.slice(0, 7).toLowerCase();

/**
 * Material You takes the colors from the wallpaper. Older phones, and wallpapers that give only
 * grays, get a palette made from the Boots orange.
 */
export const SEED =
  isDynamicColorAvailable && !isGray(hex(getMaterialColors({ scheme: 'dark' }).primary)) ? undefined : '#ff9310';

const m = getMaterialColors({ scheme: 'dark', seedColor: SEED });

export const palette = {
  bg: hex(m.surface),
  bar: hex(m.surfaceContainer),
  card: hex(m.surfaceContainerHigh),
  cardPressed: hex(m.surfaceContainerHighest),
  recessed: hex(m.surfaceContainer),
  raised: hex(m.surfaceContainerHighest),
  selected: hex(m.secondaryContainer),
  border: hex(m.outlineVariant),
  borderStrong: hex(m.outline),
  text: hex(m.onSurface),
  secondary: hex(m.onSurfaceVariant),
  muted: hex(m.onSurfaceVariant),
  code: hex(m.onSurfaceVariant),
  codeBg: hex(m.surfaceContainerLowest),
  accent: hex(m.primary),
  onAccent: hex(m.onPrimary),
  red: hex(m.error),
};

/** A whole Material palette made from the bot's color. Gray bots use the colors of the app. */
export function makeTones(color: string): Tones {
  const c = isGray(color) ? m : getMaterialColors({ scheme: 'dark', seedColor: color });
  const surface = hex(c.surface);
  const container = hex(c.primaryContainer);
  return {
    top: container,
    deep: mix(hex(c.onPrimary), '#000000', 0.25),
    panel: hex(c.surfaceContainerLowest),
    card: mix(surface, container, 0.55),
    text: hex(c.onPrimaryContainer),
    secondary: hex(c.onSurfaceVariant),
    bubble: hex(c.secondaryContainer),
    onBubble: hex(c.onSecondaryContainer),
    mine: hex(c.primary),
    onMine: hex(c.onPrimary),
  };
}
