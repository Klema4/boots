import { Stack } from 'expo-router';
import { useHeaderHeight } from 'expo-router/react-navigation';
import { View } from 'react-native';
import { useTheme } from '../lib/theme';
import type { HeaderProps } from './Header.types';
import { InBar } from './native.ios';
import { T } from './text';

export type { HeaderProps };

/** The space that content under the bar must leave free. */
export const useHeaderInset = useHeaderHeight;

/** The system navigation bar. The tabs give it a large title. See TabStack. */
export function Header({ title, subtitle: line, left, right, back = true }: HeaderProps) {
  const theme = useTheme();
  // The large title of a main screen has no room for a second line.
  const subtitle = back ? line : undefined;
  return (
    <Stack.Screen
      options={{
        headerShown: true,
        title,
        headerTintColor: theme.text,
        // Content scrolls under the glass. See useHeaderInset.
        headerTransparent: true,
        headerBackButtonDisplayMode: 'minimal',
        ...(left || subtitle ? {
          headerTitle: () => (
            <View style={{ flexDirection: 'row', alignItems: 'center', gap: 10 }}>
              {left}
              <View style={{ flexShrink: 1 }}>
                <T bold numberOfLines={1}>{title}</T>
                {!!subtitle && <T size="tiny" color={theme.muted} numberOfLines={1}>{subtitle}</T>}
              </View>
            </View>
          ),
        } : {}),
        // The bar draws the glass around its buttons.
        headerRight: right
          ? () => <InBar value><View style={{ flexDirection: 'row' }}>{right}</View></InBar>
          : undefined,
      }}
    />
  );
}
