import { router } from 'expo-router';
import { useEffect } from 'react';
import { Pressable, StyleSheet, View } from 'react-native';
import Animated, { FadeIn, useAnimatedStyle, useSharedValue, withTiming } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import type { ChatHeaderProps } from './ChatHeader.types';
import { Cookie } from './Cookie';
import { Icon } from './icons';
import { IconButton } from './native';
import { T } from './text';

/** The header is above the messages here, not over them as on iOS. */
export const useChatInset = () => 0;

export function ChatHeader({ tones, avatar, name, activity, onOpen, right }: ChatHeaderProps) {
  const insets = useSafeAreaInsets();
  const busy = !!activity;
  const line = useSharedValue(busy ? 1 : 0);
  useEffect(() => {
    line.value = withTiming(busy ? 1 : 0, { duration: 220 });
  }, [busy, line]);
  const room = useAnimatedStyle(() => ({ height: 18 * line.value, opacity: line.value }));
  return (
    <View style={{ paddingTop: insets.top, paddingBottom: 12, backgroundColor: tones.top }}>
      <View style={styles.buttons}>
        <IconButton
          icon="back"
          label="Back"
          color={tones.text}
          background={tones.deep}
          onPress={() => (router.canGoBack() ? router.back() : router.replace('/'))}
        />
        <View style={{ flexDirection: 'row', gap: 4 }}>{right}</View>
      </View>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={[name, activity, 'Bot settings'].filter(Boolean).join(', ')}
        disabled={!onOpen}
        onPress={onOpen}
        style={styles.bot}
      >
        <Cookie color={tones.deep} size={104} turning={busy}>{avatar(62)}</Cookie>
        <View style={styles.name}>
          <T bold size="heading" color={tones.text} numberOfLines={1} style={{ flexShrink: 1 }}>{name}</T>
          {onOpen && <Icon name="next" size={18} color={tones.secondary} />}
        </View>
        <Animated.View style={[{ overflow: 'hidden' }, room]}>
          {busy && (
            <Animated.View key={activity} entering={FadeIn.duration(180)}>
              <T size="tiny" color={tones.secondary} numberOfLines={1}>{activity}</T>
            </Animated.View>
          )}
        </Animated.View>
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  buttons: { flexDirection: 'row', justifyContent: 'space-between', paddingHorizontal: 10, paddingTop: 6 },
  // Between the buttons, with two of them on the right.
  bot: { alignSelf: 'center', alignItems: 'center', marginTop: -50, width: '50%' },
  name: { flexDirection: 'row', alignItems: 'center', gap: 2, maxWidth: '100%', marginTop: 4 },
});
