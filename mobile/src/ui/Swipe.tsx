import * as Haptics from 'expo-haptics';
import { createContext, use, useState, type ReactNode } from 'react';
import { Pressable, View, type StyleProp, type ViewStyle } from 'react-native';
import { GestureDetector, ScrollView, usePanGesture, type PanGesture } from 'react-native-gesture-handler';
import Animated, { useAnimatedStyle, useSharedValue, withSpring } from 'react-native-reanimated';
import { scheduleOnRN } from 'react-native-worklets';
import { useLook } from '../lib/theme';
import { Icon } from './icons';

/** How far a message has to be pulled. */
const FAR = 56;
const SIZE = 36;
/** Swipes that start this close to the edge of the screen go back instead. */
export const EDGE = 24;

const tick = () => void Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Light).catch(() => {});

const Pull = createContext<PanGesture | undefined>(undefined);

/** Something in a message that may be wider than it. Then it scrolls sideways instead of pulling the message. */
export function Wide({ onLongPress, style, children }: { onLongPress?: () => void; style: StyleProp<ViewStyle>; children: ReactNode }) {
  const pull = use(Pull);
  const [room, setRoom] = useState(0);
  const [width, setWidth] = useState(0);
  const wide = width > room + 1;
  return (
    <ScrollView
      horizontal
      scrollEnabled={wide}
      block={wide ? pull : undefined}
      onLayout={(event) => setRoom(event.nativeEvent.layout.width)}
      onContentSizeChange={setWidth}
      style={{ flexGrow: 0 }}
    >
      {/* On Android nothing scrolls inside a bubble that takes the touches, so this takes them instead. */}
      <Pressable onLongPress={onLongPress} delayLongPress={280} style={style}>{children}</Pressable>
    </ScrollView>
  );
}

/** Pull a message to either side and let go to reply to it. */
export function Swipe({ enabled, color, ink, onSwipe, children }: {
  enabled: boolean;
  /** Of the arrow that comes out from behind the message. */
  color: string;
  ink: string;
  onSwipe: () => void;
  children: ReactNode;
}) {
  const { springs } = useLook();
  const x = useSharedValue(0);
  const start = useSharedValue(0);
  const ready = useSharedValue(false);
  const pan = usePanGesture({
    enabled,
    // Scrolling the chat goes first.
    activeOffsetX: [-14, 14],
    failOffsetY: [-10, 10],
    maxPointers: 1,
    hitSlop: { horizontal: -EDGE },
    onActivate: (event) => {
      start.value = event.translationX;
      ready.value = false;
    },
    onUpdate: (event) => {
      const moved = event.translationX - start.value;
      const away = Math.abs(moved);
      // Past the point where it is enough, the message resists.
      x.value = Math.sign(moved) * (away < FAR ? away : FAR + (away - FAR) * 0.2);
      const enough = away >= FAR;
      if (enough && !ready.value) scheduleOnRN(tick);
      ready.value = enough;
    },
    onDeactivate: (event) => {
      if (ready.value && !event.canceled) scheduleOnRN(onSwipe);
    },
    onFinalize: () => {
      ready.value = false;
      x.value = withSpring(0, springs.fast);
    },
  });
  const message = useAnimatedStyle(() => ({ transform: [{ translateX: x.value }] }));
  const arrow = useAnimatedStyle(() => {
    const progress = Math.min(1, Math.abs(x.value) / FAR);
    return {
      opacity: progress,
      // It stays on the side the message leaves.
      left: x.value > 0 ? 12 : undefined,
      right: x.value > 0 ? undefined : 12,
      borderRadius: SIZE * (0.5 - 0.2 * (progress === 1 ? 1 : 0)),
      transform: [{ scale: 0.4 + 0.6 * progress }],
    };
  });
  return (
    <GestureDetector gesture={pan}>
      <View>
        <Animated.View
          pointerEvents="none"
          style={[
            { position: 'absolute', top: '50%', marginTop: -SIZE / 2, width: SIZE, height: SIZE, backgroundColor: color, alignItems: 'center', justifyContent: 'center' },
            arrow,
          ]}
        >
          <Icon name="reply" size={20} color={ink} />
        </Animated.View>
        <Animated.View style={message}><Pull value={pan}>{children}</Pull></Animated.View>
      </View>
    </GestureDetector>
  );
}
