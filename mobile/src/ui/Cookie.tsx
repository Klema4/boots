import { useEffect, type ReactNode } from 'react';
import { StyleSheet, View } from 'react-native';
import Animated, {
  Easing, cancelAnimation, useAnimatedStyle, useSharedValue, withRepeat, withTiming,
} from 'react-native-reanimated';
import Svg, { Path } from 'react-native-svg';
import { useStill } from './motion';

const LOBES = 9;
const STEP = 360 / LOBES;

// A circle with soft waves on its edge, like the cookie shapes of Material 3 Expressive.
const OUTLINE = `M${Array.from({ length: 180 }, (_, i) => {
  const angle = (i / 180) * 2 * Math.PI;
  const r = 47.2 + 2.8 * Math.cos(LOBES * angle);
  return `${(50 + r * Math.sin(angle)).toFixed(2)} ${(50 - r * Math.cos(angle)).toFixed(2)}`;
}).join('L')}Z`;

/** The shape behind a bot. It turns while the bot is working. */
export function Cookie({ color, size, turning, children }: { color: string; size: number; turning?: boolean; children: ReactNode }) {
  const still = useStill();
  const angle = useSharedValue(0);
  useEffect(() => {
    if (!turning || still) return;
    angle.value = withRepeat(withTiming(angle.value + 360, { duration: 7000, easing: Easing.linear }), -1);
    return () => {
      cancelAnimation(angle);
      // Finishes at the next wave, where the shape looks the same as at the start.
      angle.value = withTiming(Math.ceil(angle.value / STEP) * STEP, { duration: 400, easing: Easing.out(Easing.quad) });
    };
  }, [turning, still, angle]);
  const turn = useAnimatedStyle(() => ({ transform: [{ rotate: `${angle.value}deg` }] }));
  return (
    <View style={{ width: size, height: size, alignItems: 'center', justifyContent: 'center' }}>
      <Animated.View style={[StyleSheet.absoluteFill, turn]}>
        <Svg width={size} height={size} viewBox="0 0 100 100"><Path d={OUTLINE} fill={color} /></Svg>
      </Animated.View>
      {children}
    </View>
  );
}
