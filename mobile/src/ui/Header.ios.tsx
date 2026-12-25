import { Stack } from 'expo-router';
import { useHeaderHeight } from 'expo-router/react-navigation';
import { View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { theme } from '../lib/theme';
import type { HeaderProps } from './Header.types';
import { InBar } from './native.ios';
import { T } from './text';

export type { HeaderProps };

/** The space that content under the bar must leave free. */
export const useHeaderInset = useHeaderHeight;

/** Pushed screens use the system navigation bar, the first screens a large title. */
export function Header({ title, subtitle, left, right, back = true }: HeaderProps) {
  const insets = useSafeAreaInsets();
  if (back) {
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
  return (
    <View
      style={{
        flexDirection: 'row', alignItems: 'center', paddingTop: insets.top + 6, paddingHorizontal: 16,
        paddingBottom: 8, minHeight: 56,
      }}
    >
      <T bold size="title" numberOfLines={1} style={{ flex: 1 }}>{title}</T>
      {right}
    </View>
  );
}
