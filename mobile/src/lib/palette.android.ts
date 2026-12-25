import { getMaterialColors, isDynamicColorAvailable, type MaterialColors } from '@expo/ui/jetpack-compose';
import { requireNativeModule } from 'expo';
import type { Appearance } from './appearance';
import { isGray, mix, type Palette, type Theme, type Tones } from './color';

export const DEFAULTS: Appearance = { mode: 'system', colors: 'phone', text: 2, font: 'app', motion: 'lively', header: 'large' };
/** Material You, from Android 12. */
export const PHONE_COLORS = isDynamicColorAvailable;

const ORANGE = '#ff9310';
/** See PhonePalette.kt in modules/expressive. */
const { phonePalette } = requireNativeModule<{ phonePalette: (dark: boolean) => Record<string, string> | null }>('BootsExpressive');
// The rest of the app expects #rrggbb.
const hex = (color: string) => color.slice(0, 7).toLowerCase();

function toTheme(m: MaterialColors, dark: boolean): Theme {
  return {
    // Light surfaces are the brightest on top, dark ones get lighter toward the reader.
    bg: hex(dark ? m.surface : m.surfaceContainer),
    sheet: hex(dark ? m.surfaceContainer : m.surface),
    card: hex(m.surfaceContainerHigh),
    cardPressed: hex(m.surfaceContainerHighest),
    recessed: hex(dark ? m.surfaceContainerHigh : m.surfaceBright),
    raised: hex(m.surfaceContainerHighest),
    selected: hex(m.secondaryContainer),
    onSelected: hex(m.onSecondaryContainer),
    border: hex(m.outlineVariant),
    borderStrong: hex(m.outline),
    text: hex(m.onSurface),
    secondary: hex(m.onSurfaceVariant),
    muted: hex(m.onSurfaceVariant),
    code: hex(m.onSurfaceVariant),
    codeBg: hex(dark ? m.surfaceContainerLowest : m.surfaceContainer),
    accent: hex(m.primary),
    onAccent: hex(m.onPrimary),
    red: hex(m.error),
    green: dark ? '#34d399' : '#0b7a55',
    blue: dark ? '#6eafff' : '#1a5fc4',
  };
}

function toTones(m: MaterialColors, dark: boolean): Tones {
  const surface = hex(dark ? m.surface : m.surfaceContainer);
  const container = hex(m.primaryContainer);
  return {
    top: container,
    deep: dark ? mix(hex(m.onPrimary), '#000000', 0.25) : mix(container, '#ffffff', 0.62),
    panel: hex(m.surface),
    card: mix(surface, container, dark ? 0.55 : 0.7),
    text: hex(m.onPrimaryContainer),
    secondary: hex(m.onSurfaceVariant),
    bubble: hex(m.secondaryContainer),
    onBubble: hex(m.onSecondaryContainer),
    mine: hex(m.primary),
    onMine: hex(m.onPrimary),
  };
}

export function makePalette(colors: Appearance['colors'], dark: boolean): Palette {
  const scheme = dark ? 'dark' : 'light';
  const seed = colors.startsWith('#') ? colors : PHONE_COLORS ? undefined : ORANGE;
  const native = (!seed && phonePalette(dark)) || undefined;
  const m: MaterialColors = { ...getMaterialColors({ scheme, seedColor: seed }), ...native };
  const shared = toTones(m, dark);
  return {
    seed,
    native,
    theme: toTheme(m, dark),
    // No palette can be made from a gray bot, so it uses the colors of the app.
    tones: (color) => (colors === 'bots' && !isGray(color) ? toTones(getMaterialColors({ scheme, seedColor: color }), dark) : shared),
  };
}

/** Changes when the person picks another wallpaper or palette. */
export const phoneColors = () => (PHONE_COLORS ? Object.values(phonePalette(true) ?? getMaterialColors({ scheme: 'dark' })).join() : '');
