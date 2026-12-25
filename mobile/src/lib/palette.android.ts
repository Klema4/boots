import { getMaterialColors, isDynamicColorAvailable } from '@expo/ui/jetpack-compose';

/** Material You takes the colors from the wallpaper. Older phones get a palette made from the Boots orange. */
export const SEED = isDynamicColorAvailable ? undefined : '#ff9310';

const m = getMaterialColors({ scheme: 'dark', seedColor: SEED });
// The rest of the app expects #rrggbb.
const hex = (color: string) => color.slice(0, 7).toLowerCase();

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
