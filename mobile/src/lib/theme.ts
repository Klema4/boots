import * as SecureStore from 'expo-secure-store';
import { useSyncExternalStore } from 'react';
import { AppState, Appearance as System, StyleSheet, type ImageStyle, type TextStyle, type ViewStyle } from 'react-native';
import { SPRINGS, TEXT_SCALES, parseAppearance, type Appearance } from './appearance';
import { inkOn, isDark, isLight, type Palette, type Tones } from './color';
import { font, type Font, type Weight } from './fonts';
import { DEFAULTS, makePalette, phoneColors } from './palette';
import { TYPE, type TextSize } from './type';
import type { Bot } from './types';

export { inkOn, type Tones };

export type Look = Palette & {
  appearance: Appearance;
  dark: boolean;
  scheme: 'light' | 'dark';
  /** The style of a text. */
  text: (size: TextSize, weight?: Weight) => Font & { fontSize: number; lineHeight: number };
  springs: (typeof SPRINGS)['lively'];
  /** A color of a bot or a service as text or an icon on the background. */
  tint: (hex: string) => string;
};

const KEY = 'boots.appearance';

function saved() {
  try {
    return parseAppearance(SecureStore.getItem(KEY), DEFAULTS);
  } catch {
    return DEFAULTS;
  }
}

let appearance = saved();
let phone = phoneColors();
let look = build();
const listeners = new Set<() => void>();

function build(): Look {
  const { mode, colors, text, motion } = appearance;
  const dark = mode === 'system' ? System.getColorScheme() !== 'light' : mode === 'dark';
  const palette = makePalette(colors, dark);
  // Kept, so that the palette of a bot can be compared by reference.
  const tones = new Map<string, Tones>();
  const scale = TEXT_SCALES[text];
  return {
    ...palette,
    appearance,
    dark,
    scheme: dark ? 'dark' : 'light',
    tones: (color) => {
      let found = tones.get(color);
      if (!found) tones.set(color, (found = palette.tones(color)));
      return found;
    },
    text: (size, weight = 'Regular') => {
      const [fontSize, lineHeight] = TYPE[size];
      return { fontSize: fontSize * scale, lineHeight: lineHeight * scale, ...font(weight, appearance.font === 'app') };
    },
    springs: SPRINGS[motion],
    tint: (hex) => ((dark ? isDark(hex) : isLight(hex)) ? palette.theme.secondary : hex),
  };
}

function rebuild() {
  look = build();
  for (const listener of listeners) listener();
}

const applyMode = () => System.setColorScheme(appearance.mode === 'system' ? 'unspecified' : appearance.mode);
// Keyboards, dialogs and system bars follow the choice too.
if (appearance.mode !== 'system') applyMode();
System.addChangeListener(() => {
  if (appearance.mode === 'system') rebuild();
});
// The wallpaper can change while the app is in the background.
AppState.addEventListener('change', (state) => {
  if (state !== 'active') return;
  const now = phoneColors();
  if (now === phone) return;
  phone = now;
  rebuild();
});

export function setAppearance(change: Partial<Appearance>) {
  const mode = appearance.mode;
  appearance = { ...appearance, ...change };
  if (appearance.mode !== mode) applyMode();
  rebuild();
  SecureStore.setItemAsync(KEY, JSON.stringify(appearance)).catch(() => {});
}
export const resetAppearance = () => setAppearance(DEFAULTS);
export const isDefault = (a: Appearance) => (Object.keys(DEFAULTS) as (keyof Appearance)[]).every((key) => a[key] === DEFAULTS[key]);

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** The colors, text styles and motion that the person chose. */
export const useLook = () => useSyncExternalStore(subscribe, () => look);
export const useTheme = () => useLook().theme;

/** Like StyleSheet.create, for styles that depend on the look. */
export function makeStyles<S extends Record<string, ViewStyle | TextStyle | ImageStyle>>(make: (look: Look) => S) {
  let of: Look | undefined;
  let styles: S;
  return () => {
    const now = useLook();
    if (of !== now) {
      of = now;
      styles = StyleSheet.create(make(now)) as S;
    }
    return styles;
  };
}

// The same order as in the desktop app, for bots without a color of their own.
const PALETTE = ['#ff9310', '#2086ff', '#10c96f', '#ec3589', '#11bca6', '#9353f8'];

export function botColor(bot: Pick<Bot, 'accent_color'> | undefined, index = 0) {
  const own = bot?.accent_color;
  return own && /^#[0-9a-f]{6}$/i.test(own) ? own : PALETTE[Math.max(index, 0) % PALETTE.length];
}
