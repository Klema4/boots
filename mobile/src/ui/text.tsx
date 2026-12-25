import { Platform, Text, type TextProps } from 'react-native';
import { theme } from '../lib/theme';

const sizes = { title: Platform.OS === 'android' ? 32 : 30, heading: 18, body: 16, small: 14, tiny: 12.5 } as const;

export function T({
  size = 'body', color = theme.text, bold, style, ...props
}: TextProps & { size?: keyof typeof sizes; color?: string; bold?: boolean }) {
  return (
    <Text
      {...props}
      style={[
        { color, fontSize: sizes[size], lineHeight: sizes[size] * 1.38 },
        bold && { fontWeight: '600' },
        style,
      ]}
    />
  );
}
