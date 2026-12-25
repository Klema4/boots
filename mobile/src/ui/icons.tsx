import { SymbolView } from 'expo-symbols';
import { View } from 'react-native';
import { useTheme } from '../lib/theme';
import { GLYPHS, type IconName } from './glyphs';

export type { IconName };

export function Icon({ name, size = 22, color }: { name: IconName; size?: number; color?: string }) {
  const theme = useTheme();
  return (
    // Decoration only. On Android the symbol is a character that a screen reader would read out.
    <View accessibilityElementsHidden importantForAccessibility="no-hide-descendants">
      <SymbolView name={GLYPHS[name]} size={size} tintColor={color ?? theme.text} style={{ width: size, height: size }} />
    </View>
  );
}
