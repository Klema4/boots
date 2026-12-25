import { router } from 'expo-router';
import { StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { useTheme } from '../lib/theme';
import type { HeaderProps } from './Header.types';
import { IconButton } from './native';
import { T } from './text';

export type { HeaderProps };

/** The header is above the content here, not over it as on iOS. */
export const useHeaderInset = () => 0;

export function Header({
  title, subtitle, left, right, back = true,
}: HeaderProps) {
  const theme = useTheme();
  const insets = useSafeAreaInsets();
  return (
    <View style={[styles.header, !back && styles.first, { paddingTop: insets.top + (back ? 6 : 20), backgroundColor: theme.bg }]}>
      {back && (
        <IconButton
          icon="back"
          label="Back"
          background={theme.card}
          onPress={() => (router.canGoBack() ? router.back() : router.replace('/'))}
        />
      )}
      {left}
      <View style={{ flex: 1, marginLeft: back ? 4 : 12 }}>
        {/* A main screen starts with a large, light title. */}
        <T bold={back} numberOfLines={1} size={back ? 'title' : 'display'}>{title}</T>
        {!!subtitle && <T size={back ? 'tiny' : 'small'} color={theme.muted} numberOfLines={1}>{subtitle}</T>}
      </View>
      {right}
    </View>
  );
}

const styles = StyleSheet.create({
  header: {
    flexDirection: 'row', alignItems: 'center', gap: 8, paddingHorizontal: 8, paddingBottom: 8,
    minHeight: 64,
  },
  first: { paddingBottom: 12 },
});
