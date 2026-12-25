import { StatusBar } from 'expo-status-bar';
import { useEffect, useState } from 'react';
import { Modal, StyleSheet, useWindowDimensions, View } from 'react-native';
import {
  GestureDetector, GestureHandlerRootView, useExclusiveGestures, usePanGesture, usePinchGesture, useSimultaneousGestures, useTapGesture,
} from 'react-native-gesture-handler';
import Animated, { useAnimatedStyle, useSharedValue, withSpring } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { scheduleOnRN } from 'react-native-worklets';
import { useLook } from '../lib/theme';
import { IconButton, useSideInsets } from './native';

const LARGEST = 6;
/** After a double tap. */
const CLOSER = 2.5;
/** How far to pull a photo to put it away. */
const AWAY = 110;

/** A photo over the whole screen. Pinch or double tap to look closer, pull it up or down to close it. */
export function PhotoViewer({ uri, onClose }: { uri: string | null; onClose: () => void }) {
  return (
    <Modal visible={!!uri} transparent animationType="fade" statusBarTranslucent navigationBarTranslucent onRequestClose={onClose}>
      {/* On Android a modal is a window of its own, with its own touches. */}
      <GestureHandlerRootView style={{ flex: 1 }}>{uri && <Photo key={uri} uri={uri} onClose={onClose} />}</GestureHandlerRootView>
    </Modal>
  );
}

function Photo({ uri, onClose }: { uri: string; onClose: () => void }) {
  const { springs } = useLook();
  const insets = useSafeAreaInsets();
  const sides = useSideInsets();
  const { width, height } = useWindowDimensions();
  const [size, setSize] = useState({ width: 1, height: 1 });
  const fit = Math.min(width / size.width, height / size.height);
  const [w, h] = [size.width * fit, size.height * fit];
  const scale = useSharedValue(1);
  const x = useSharedValue(0);
  const y = useSharedValue(0);

  /** Zooms so that the point under the finger stays there. */
  const zoom = (to: number, atX: number, atY: number) => {
    'worklet';
    const by = to / scale.value;
    const [fx, fy] = [atX - width / 2, atY - height / 2];
    return { x: fx - (fx - x.value) * by, y: fy - (fy - y.value) * by };
  };
  /** Springs back when the photo is too small, too large or past its edge. */
  const settle = (to: number, toX: number, toY: number) => {
    'worklet';
    const end = Math.min(LARGEST, Math.max(1, to));
    const [roomX, roomY] = [Math.max(0, (w * end - width) / 2), Math.max(0, (h * end - height) / 2)];
    scale.value = withSpring(end, springs.normal);
    x.value = withSpring(Math.min(roomX, Math.max(-roomX, toX)), springs.normal);
    y.value = withSpring(Math.min(roomY, Math.max(-roomY, toY)), springs.normal);
  };
  // The edges move when the phone is turned.
  useEffect(() => {
    scale.value = 1;
    x.value = 0;
    y.value = 0;
  }, [width, height, scale, x, y]);

  const pinch = usePinchGesture({
    onUpdate: (event) => {
      const to = Math.min(LARGEST * 1.2, Math.max(0.7, scale.value * event.scaleChange));
      const moved = zoom(to, event.focalX, event.focalY);
      scale.value = to;
      x.value = moved.x;
      y.value = moved.y;
    },
    onDeactivate: () => settle(scale.value, x.value, y.value),
  });
  const pan = usePanGesture({
    minDistance: 6,
    onUpdate: (event) => {
      if (scale.value > 1) x.value += event.changeX;
      y.value += event.changeY;
    },
    onDeactivate: (event) => {
      if (scale.value <= 1.01 && event.numberOfPointers <= 1 && (Math.abs(y.value) > AWAY || Math.abs(event.velocityY) > 1200)) {
        scheduleOnRN(onClose);
      } else {
        settle(scale.value, x.value + event.velocityX * 0.08, y.value + event.velocityY * 0.08);
      }
    },
  });
  const twice = useTapGesture({
    numberOfTaps: 2,
    onActivate: (event) => {
      const to = scale.value > 1.01 ? 1 : CLOSER;
      const moved = zoom(to, event.x, event.y);
      settle(to, moved.x, moved.y);
    },
  });
  const once = useTapGesture({
    onActivate: () => {
      if (scale.value <= 1.01) scheduleOnRN(onClose);
    },
  });
  const gesture = useExclusiveGestures(useSimultaneousGestures(pinch, pan), twice, once);

  const photo = useAnimatedStyle(() => ({ transform: [{ translateX: x.value }, { translateY: y.value }, { scale: scale.value }] }));
  // The chat shows through while the photo is being put away.
  const behind = useAnimatedStyle(() => ({ opacity: scale.value > 1.01 ? 1 : 1 - Math.min(0.6, Math.abs(y.value) / 400) }));
  return (
    <>
      <StatusBar style="light" />
      <Animated.View style={[StyleSheet.absoluteFill, { backgroundColor: '#000000' }, behind]} />
      <GestureDetector gesture={gesture}>
        <View collapsable={false} style={{ flex: 1, overflow: 'hidden' }}>
          <Animated.Image
            source={{ uri }}
            accessibilityLabel="Photo"
            resizeMode="contain"
            // Android would otherwise shrink large photos, and zooming would only show blur.
            resizeMethod="scale"
            onLoad={({ nativeEvent: { source } }) => setSize({ width: source.width || 1, height: source.height || 1 })}
            style={[{ flex: 1 }, photo]}
          />
        </View>
      </GestureDetector>
      <View style={{ position: 'absolute', top: insets.top + 8, right: 12 + sides.right }}>
        <IconButton icon="close" label="Close photo" color="#ffffff" background="#2c2c2e" onPress={onClose} />
      </View>
    </>
  );
}
