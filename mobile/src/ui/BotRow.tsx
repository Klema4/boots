import type { ReactNode } from 'react';
import { Pressable, StyleSheet, View } from 'react-native';
import type { BotRowProps } from './BotRow.types';
import { T } from './text';

export function BotList({ children }: { children: ReactNode }) {
  // Room for the floating button at the end.
  return <View style={{ gap: 8, paddingBottom: 88 }}>{children}</View>;
}

/** A card in the color of the bot. */
export function BotRow({ avatar, tones: t, name, shared, preview, time, onPress, onLongPress }: BotRowProps) {
  return (
    // The wrapper cuts the ripple to the shape of the card.
    <View style={[styles.card, { backgroundColor: t.card }]}>
      <Pressable
        accessibilityRole="button"
        onPress={onPress}
        onLongPress={onLongPress}
        android_ripple={{ color: `${t.text}1f` }}
        style={styles.bot}
      >
        {avatar(64)}
        <View style={{ flex: 1, gap: 2 }}>
          <View style={{ flexDirection: 'row', gap: 8, alignItems: 'center' }}>
            <T bold color={t.text} numberOfLines={1} style={{ fontSize: 20, lineHeight: 27, flex: 1 }}>{name}</T>
            {shared && <T size="tiny" color={t.secondary}>Shared</T>}
            {!!time && <T size="tiny" color={t.secondary}>{time}</T>}
          </View>
          <T size="small" color={t.secondary} numberOfLines={2}>{preview}</T>
        </View>
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  card: { borderRadius: 32, overflow: 'hidden' },
  bot: { flexDirection: 'row', alignItems: 'center', gap: 16, padding: 16, minHeight: 100 },
});
