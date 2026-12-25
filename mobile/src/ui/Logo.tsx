import { memo } from 'react';
import { Image, StyleSheet, Text, View } from 'react-native';
import { logo } from '../lib/logos';
import { useLook } from '../lib/theme';

/** The mark of a service on a tile. Services without one get their first letter. */
export const Logo = memo(function Logo({ id, name, color, size = 44, off }: {
  id: string; name: string; color?: string; size?: number; off?: boolean;
}) {
  const { theme, tint, dark } = useLook();
  const mark = logo(id);
  const inside = mark?.full ? size : size * 0.6;
  return (
    <View
      accessibilityElementsHidden
      importantForAccessibility="no-hide-descendants"
      style={[styles.tile, { width: size, height: size, borderRadius: size * 0.28, backgroundColor: mark?.pale && !dark ? '#2b2b30' : theme.raised }, off && { opacity: 0.4 }]}
    >
      {mark ? (
        <Image
          source={mark.source}
          style={[{ width: inside, height: inside }, mark.white && !dark && { tintColor: '#1b1b1f' }]}
          resizeMode="contain"
          fadeDuration={0}
        />
      ) : (
        <Text allowFontScaling={false} style={{ color: tint(color ?? theme.secondary), fontWeight: '700', fontSize: size * 0.44 }}>
          {name.trim().slice(0, 1).toUpperCase()}
        </Text>
      )}
    </View>
  );
});

const styles = StyleSheet.create({
  tile: { alignItems: 'center', justifyContent: 'center', overflow: 'hidden' },
});
