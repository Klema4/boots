import { Platform, Text, type TextProps } from 'react-native';
import { font } from '../lib/fonts';
import { theme } from '../lib/theme';

const ANDROID = Platform.OS === 'android';
const sizes = ANDROID
  ? { title: 40, heading: 22, body: 16, small: 14, tiny: 12.5 }
  // The text styles of iOS.
  : { title: 34, heading: 20, body: 17, small: 15, tiny: 13 };

export function T({
  size = 'body', color = theme.text, bold, style, ...props
}: TextProps & { size?: keyof typeof sizes; color?: string; bold?: boolean }) {
  const large = size === 'title' || size === 'heading';
  return (
    <Text
      {...props}
      style={[
        { color, fontSize: sizes[size], lineHeight: sizes[size] * (large ? 1.2 : 1.38) },
        font(bold ? (large ? 'ExtraBold' : 'SemiBold') : 'Regular'),
        style,
      ]}
    />
  );
}
