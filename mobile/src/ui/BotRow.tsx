import type { ReactNode } from 'react';
import { View } from 'react-native';
import type { BotRowProps } from './BotRow.types';
import { Morph } from './motion';
import { T } from './text';

export function BotList({ children }: { children: ReactNode }) {
  return <View style={{ gap: 8 }}>{children}</View>;
}

/** A card in the color of the bot. */
export function BotRow({ avatar, tones: t, name, shared, preview, time, onPress, onLongPress }: BotRowProps) {
  return (
    <Morph
      radius={28}
      held={18}
      color={t.card}
      accessibilityRole="button"
      onPress={onPress}
      onLongPress={onLongPress}
      style={{ flexDirection: 'row', alignItems: 'center', gap: 16, padding: 16, minHeight: 88 }}
    >
      {avatar(56)}
      <View style={{ flex: 1, gap: 2 }}>
        <View style={{ flexDirection: 'row', gap: 8, alignItems: 'center' }}>
          <T bold color={t.text} numberOfLines={1} style={{ flex: 1 }}>{name}</T>
          {shared && <T size="tiny" color={t.secondary}>Shared</T>}
          {!!time && <T size="tiny" color={t.secondary}>{time}</T>}
        </View>
        <T size="small" color={t.secondary} numberOfLines={2}>{preview}</T>
      </View>
    </Morph>
  );
}
