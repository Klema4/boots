import { SymbolView } from 'expo-symbols';
import { View } from 'react-native';
import { theme } from '../lib/theme';
import { GLYPHS, type IconName } from './glyphs';

export type { IconName };

export function Icon({ name, size = 22, color = theme.text }: { name: IconName; size?: number; color?: string }) {
  return (
    // Decoration only. On Android the symbol is a character that a screen reader would read out.
    <View accessibilityElementsHidden importantForAccessibility="no-hide-descendants">
      <SymbolView name={GLYPHS[name]} size={size} tintColor={color} style={{ width: size, height: size }} />
    </View>
  );
}
