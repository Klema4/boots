import { router } from 'expo-router';
import { Pressable, StyleSheet, View, useWindowDimensions } from 'react-native';
import Animated, { FadeIn, useAnimatedStyle } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { useLook } from '../lib/theme';
import type { ChatHeaderProps } from './ChatHeader.types';
import { Cookie } from './Cookie';
import { Icon } from './icons';
import { useSpring } from './motion';
import { IconButton } from './native';
import { T } from './text';

/** The header is above the messages here, not over them as on iOS. */
export const useChatInset = () => 0;

export function ChatHeader({ tones, avatar, name, activity, onOpen, right }: ChatHeaderProps) {
  const insets = useSafeAreaInsets();
  const { fontScale } = useWindowDimensions();
  const { appearance, text } = useLook();
  const small = appearance.header === 'small';
  const busy = !!activity;
  const line = useSpring(busy ? 1 : 0);
  const lineHeight = text('tiny').lineHeight * fontScale + 2;
  const room = useAnimatedStyle(() => ({ height: Math.max(0, lineHeight * line.value), opacity: line.value }));
  const back = (
    <IconButton
      icon="back"
      label="Back"
      color={tones.text}
      background={tones.deep}
      onPress={() => (router.canGoBack() ? router.back() : router.replace('/'))}
    />
  );
  const buttons = <View style={{ flexDirection: 'row', gap: 4 }}>{right}</View>;
  const bot = (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={[name, activity, 'Bot settings'].filter(Boolean).join(', ')}
      disabled={!onOpen}
      onPress={onOpen}
      style={small ? styles.small : styles.large}
    >
      <Cookie color={tones.deep} size={small ? 52 : 104} turning={busy}>{avatar(small ? 32 : 62)}</Cookie>
      <View style={small ? { flex: 1 } : { alignItems: 'center', maxWidth: '100%', marginTop: 4 }}>
        <View style={styles.name}>
          <T bold size="title" color={tones.text} numberOfLines={1} style={{ flexShrink: 1 }}>{name}</T>
          {onOpen && <Icon name="next" size={18} color={tones.secondary} />}
        </View>
        <Animated.View style={[{ overflow: 'hidden' }, room]}>
          {busy && (
            <Animated.View key={activity} entering={FadeIn.duration(180)}>
              <T size="tiny" color={tones.secondary} numberOfLines={1}>{activity}</T>
            </Animated.View>
          )}
        </Animated.View>
      </View>
    </Pressable>
  );
  return (
    <View style={{ paddingTop: insets.top, paddingBottom: 12, backgroundColor: tones.top }}>
      <View style={styles.buttons}>
        {back}
        {small && bot}
        {buttons}
      </View>
      {!small && bot}
    </View>
  );
}

const styles = StyleSheet.create({
  buttons: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 10, paddingHorizontal: 10, paddingTop: 6 },
  // Between the buttons, with two of them on the right.
  large: { alignSelf: 'center', alignItems: 'center', marginTop: -50, width: '50%' },
  small: { flex: 1, flexDirection: 'row', alignItems: 'center', gap: 10 },
  name: { flexDirection: 'row', alignItems: 'center', gap: 2, maxWidth: '100%' },
});
