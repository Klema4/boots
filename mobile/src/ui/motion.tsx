import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { Pressable, type PressableProps, type StyleProp, type ViewStyle } from 'react-native';
import Animated, {
  FadeInDown, FadeOutDown, useAnimatedStyle, useReducedMotion, useSharedValue, withSpring, withTiming,
} from 'react-native-reanimated';
import { scheduleOnRN } from 'react-native-worklets';
import { useLook } from '../lib/theme';

type Speed = 'fast' | 'normal' | 'slow';

/** A number that follows `target` on a spring. */
export function useSpring(target: number, speed: Speed = 'fast') {
  const { springs } = useLook();
  const value = useSharedValue(target);
  const spring = springs[speed];
  useEffect(() => {
    value.value = withSpring(target, spring);
  }, [target, spring, value]);
  return value;
}

/** Whether things that move on their own should stay still. */
export function useStill() {
  const { appearance } = useLook();
  return useReducedMotion() || appearance.motion === 'calm';
}

/** For something new on the screen, such as a message. */
export function useEntrance() {
  const { stiffness, damping } = useLook().springs.normal;
  return {
    entering: FadeInDown.springify().stiffness(stiffness).damping(damping).mass(1),
    exiting: FadeOutDown.duration(150),
  };
}

/** For a new message: it springs out of the corner where it starts. That corner is its transformOrigin. */
export function usePop() {
  const { springs } = useLook();
  return useMemo(() => () => {
    'worklet';
    return {
      initialValues: { opacity: 0, transform: [{ scale: 0.4 }] },
      animations: { opacity: withTiming(1, { duration: 120 }), transform: [{ scale: withSpring(1, springs.normal) }] },
    };
  }, [springs]);
}

/** A surface whose corners change on a spring while it is held. */
export function Morph({
  radius, held, color, style, children, onPressIn, onPressOut, ...props
}: Omit<PressableProps, 'style' | 'children'> & {
  radius: number;
  /** The radius under a finger. */
  held: number;
  color?: string;
  style?: StyleProp<ViewStyle>;
  children: ReactNode;
}) {
  const { springs, theme } = useLook();
  const press = useSharedValue(0);
  const shape = useAnimatedStyle(() => ({ borderRadius: Math.max(0, radius + (held - radius) * press.value) }));
  const move = (to: number) => {
    press.value = withSpring(to, springs.fast);
  };
  return (
    // The wrapper cuts the ripple to the shape.
    <Animated.View style={[{ overflow: 'hidden', backgroundColor: color }, shape]}>
      <Pressable
        android_ripple={{ color: `${theme.text}1f` }}
        {...props}
        onPressIn={(event) => {
          move(1);
          onPressIn?.(event);
        }}
        onPressOut={(event) => {
          move(0);
          onPressOut?.(event);
        }}
        style={style}
      >
        {children}
      </Pressable>
    </Animated.View>
  );
}

/** Something at the end of a row that makes room for itself. */
export function Appear({ on, width, gap, children }: { on: boolean; width: number; gap: number; children: ReactNode }) {
  const [shown, setShown] = useState(on);
  const { springs } = useLook();
  const size = useSharedValue(on ? 1 : 0);
  if (on && !shown) setShown(true);
  useEffect(() => {
    size.value = withSpring(on ? 1 : 0, on ? springs.fast : { ...springs.fast, overshootClamping: true }, (finished) => {
      if (finished && !on) scheduleOnRN(setShown, false);
    });
  }, [on, size, springs]);
  const room = useAnimatedStyle(() => ({ width: Math.max(0, width * size.value), marginLeft: gap * (Math.min(1, size.value) - 1) }));
  const look = useAnimatedStyle(() => ({ width, transform: [{ scale: size.value }] }));
  return (
    <Animated.View pointerEvents={on ? 'auto' : 'none'} style={[{ alignItems: 'center' }, room]}>
      {shown && <Animated.View style={look}>{children}</Animated.View>}
    </Animated.View>
  );
}

/** Turns an arrow upside down. */
export function Flip({ open, children }: { open: boolean; children: ReactNode }) {
  const turn = useSpring(open ? 1 : 0);
  const style = useAnimatedStyle(() => ({ transform: [{ rotate: `${turn.value * 180}deg` }] }));
  return <Animated.View style={style}>{children}</Animated.View>;
}

/** One of several looks. The shape behind it springs out when it is picked. */
export function Pick({
  label, selected, color, size = 50, onPress, style, children,
}: {
  label: string;
  selected: boolean;
  /** Behind the selected one. */
  color?: string;
  size?: number;
  onPress: () => void;
  style?: StyleProp<ViewStyle>;
  children: ReactNode;
}) {
  const on = useSpring(selected ? 1 : 0);
  const behind = useAnimatedStyle(() => ({ opacity: Math.min(1, on.value * 2), transform: [{ scale: 0.4 + 0.6 * on.value }] }));
  const front = useAnimatedStyle(() => ({ transform: [{ scale: 1 + 0.08 * on.value }] }));
  return (
    <Pressable
      accessibilityRole="radio"
      accessibilityLabel={label}
      accessibilityState={{ selected }}
      onPress={onPress}
      style={[{ height: size, alignItems: 'center', justifyContent: 'center' }, style]}
    >
      {color && (
        <Animated.View style={[{ position: 'absolute', width: size, height: size, borderRadius: size * 0.34, backgroundColor: color }, behind]} />
      )}
      <Animated.View style={front}>{children}</Animated.View>
    </Pressable>
  );
}

/** A round color that becomes square when it is picked. */
export function Swatch({ color, selected, size = 38, children }: { color: string; selected: boolean; size?: number; children?: ReactNode }) {
  const on = useSpring(selected ? 1 : 0);
  const shape = useAnimatedStyle(() => ({ borderRadius: size * (0.5 - 0.2 * on.value) }));
  return (
    <Animated.View style={[{ width: size, height: size, backgroundColor: color, alignItems: 'center', justifyContent: 'center' }, shape]}>
      {children}
    </Animated.View>
  );
}
