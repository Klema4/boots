import { Text, type TextProps } from 'react-native';
import { useLook } from '../lib/theme';
import type { TextSize } from '../lib/type';

/** Text in one of the sizes from lib/type. Nothing else in the app sets a font size of its own. */
export function T({ size = 'body', color, bold, style, ...props }: TextProps & { size?: TextSize; color?: string; bold?: boolean }) {
  const { theme, text } = useLook();
  return (
    <Text {...props} style={[{ color: color ?? theme.text }, text(size, bold ? 'SemiBold' : 'Regular'), style]} />
  );
}
