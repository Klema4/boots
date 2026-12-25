import { memo, useEffect } from 'react';
import { StyleSheet } from 'react-native';
import Animated, {
  Easing, cancelAnimation, useAnimatedStyle, useSharedValue,
  withDelay, withRepeat, withSequence, withTiming,
} from 'react-native-reanimated';
import Svg, { Ellipse, G, Path, Rect } from 'react-native-svg';
import catalog from '../../../assets/avatars.json';
import { blends } from '../lib/color';
import { useTheme } from '../lib/theme';
import { useStill } from './motion';

export type Face = string;
/** Drawn from the catalog. Every eye is [x, y, width, height] and every line a curve [x, y, bend x, bend y, x, y]. */
const drawn = new Map(catalog.faces.map((face) => [face.slug, face]));
export const FACES: Face[] = ['classic', 'round', 'happy', 'wink', 'smile', 'glasses', 'cyclops', ...drawn.keys()];
export const COLORS = catalog.colors;
export const SHAPES = catalog.shapes.map((shape) => shape.slug);

type Shape = { slug: string; aliases?: string[]; face: number[]; curves: number[][] };

const outlines = new Map(
  (catalog.shapes as Shape[]).flatMap((shape) => {
    const end = shape.curves[shape.curves.length - 1];
    const d = `M${end[4]} ${end[5]}${shape.curves.map((c) => `C${c.join(' ')}`).join('')}Z`;
    const entry = { slug: shape.slug, d, face: shape.face };
    return [shape.slug, ...(shape.aliases ?? [])].map((slug) => [slug, entry] as const);
  }),
);

// The same fallback as in the desktop app, so a bot looks alike on both.
const DEFAULTS = ['hexagon', 'rounded_square', 'circle', 'flower', 'dome', 'triangle'];

export function parseShape(value: string | null | undefined, id = '', index = 0) {
  const [slug, face] = (value ?? '').trim().toLowerCase().split(':');
  const known = outlines.get(slug);
  if (known) {
    return { shape: known.slug, face: FACES.includes(face) ? face : 'classic' };
  }
  if (index >= 0 && index < DEFAULTS.length) {
    return { shape: DEFAULTS[index], face: 'classic' };
  }
  let hash = 5381n;
  for (const byte of new TextEncoder().encode(id)) {
    hash = BigInt.asUintN(64, hash * 33n + BigInt(byte));
  }
  return { shape: SHAPES[Number(hash % 13n)], face: 'classic' };
}

export function shapeSlug(shape: string, face: Face) {
  return face === 'classic' ? shape : `${shape}:${face}`;
}

function ink(color: string) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16) / 255);
  return (Math.max(r, g, b) + Math.min(r, g, b)) / 2 < 0.24 ? '#f6f6f6' : '#101010';
}

function Eye({ x, y, w, h, fill }: { x: number; y: number; w: number; h: number; fill: string }) {
  return <Rect x={x - w / 2} y={y - h / 2} width={w} height={h} rx={Math.min(w, h) / 2} fill={fill} />;
}

const arc = (x: number, y: number, w: number, bend: number) =>
  `M${x - w / 2} ${y}Q${x} ${y + bend} ${x + w / 2} ${y}`;

function Eyes({ face, at: [x, y], fill }: { face: Face; at: number[]; fill: string }) {
  const line = { stroke: fill, strokeWidth: 2.8, strokeLinecap: 'round' as const, fill: 'none' };
  const custom = drawn.get(face);
  if (custom) {
    return (
      <>
        {custom.eyes.map(([dx, dy, w, h], i) => <Eye key={i} x={x + dx} y={y + dy} w={w} h={h} fill={fill} />)}
        {!!custom.lines.length && (
          <Path d={custom.lines.map(([a, b, c, d, e, f]) => `M${x + a} ${y + b}Q${x + c} ${y + d} ${x + e} ${y + f}`).join('')} {...line} />
        )}
      </>
    );
  }
  switch (face) {
    case 'round':
      return <>{[-6.6, 6.6].map((d) => <Eye key={d} x={x + d} y={y} w={9.2} h={9.6} fill={fill} />)}</>;
    case 'happy':
      return <>{[-6.6, 6.6].map((d) => <Path key={d} d={arc(x + d, y + 1, 8, -5.5)} {...line} />)}</>;
    case 'wink':
      return (
        <>
          <Eye x={x - 6.6} y={y} w={6.35} h={14.2} fill={fill} />
          <Path d={arc(x + 6.6, y + 1, 8, -5.5)} {...line} />
        </>
      );
    case 'smile':
      return (
        <>
          {[-6.6, 6.6].map((d) => <Eye key={d} x={x + d} y={y - 3.4} w={6} h={10.4} fill={fill} />)}
          <Path d={arc(x, y + 6, 9, 5.5)} {...line} />
        </>
      );
    case 'glasses':
      return (
        <>
          {[-9, 9].map((d) => (
            <G key={d}>
              <Eye x={x + d} y={y} w={5.6} h={8.6} fill={fill} />
              <Ellipse cx={x + d} cy={y} rx={7.6} ry={7.8} stroke={fill} strokeWidth={1.9} fill="none" />
            </G>
          ))}
          <Path d={`M${x - 1.6} ${y - 0.6}H${x + 1.6}`} stroke={fill} strokeWidth={1.9} />
        </>
      );
    case 'cyclops':
      return <Eye x={x} y={y} w={12} h={16} fill={fill} />;
    default:
      return <>{[-6.6, 6.6].map((d) => <Eye key={d} x={x + d} y={y} w={6.35} h={14.2} fill={fill} />)}</>;
  }
}

type Props = {
  shape: string | null | undefined;
  color: string;
  size: number;
  id?: string;
  index?: number;
  /** Blinks and gently floats. For the one avatar in focus, not for lists. */
  alive?: boolean;
  /** Bounces while the bot is writing. */
  busy?: boolean;
};

export const Avatar = memo(function Avatar({ shape, color, size, id, index, alive, busy }: Props) {
  const theme = useTheme();
  const look = parseShape(shape, id, index);
  const outline = outlines.get(look.shape)!;
  const eyes = <Eyes face={look.face} at={outline.face} fill={ink(color)} />;
  // A white bot would disappear on a white card, and a black one in the dark.
  const edge = blends(color, theme.recessed) || blends(color, theme.card) ? theme.borderStrong : undefined;
  const body = <Path d={outline.d} fill={color} stroke={edge} strokeWidth={edge && 1.5} />;
  if (!alive && !busy) {
    return (
      <Svg width={size} height={size} viewBox="0 0 64 64">
        {body}
        {eyes}
      </Svg>
    );
  }
  return (
    <Moving size={size} busy={busy} faceY={outline.face[1]} eyes={eyes}>
      {body}
    </Moving>
  );
});

function Moving({
  size, busy, faceY, eyes, children,
}: {
  size: number;
  busy?: boolean;
  faceY: number;
  eyes: React.ReactNode;
  children: React.ReactNode;
}) {
  const still = useStill();
  const bob = useSharedValue(0);
  const open = useSharedValue(1);
  useEffect(() => {
    if (still) return;
    const duration = busy ? 420 : 1900;
    const easing = Easing.inOut(Easing.sin);
    bob.value = withRepeat(
      withSequence(withTiming(1, { duration, easing }), withTiming(-1, { duration, easing })),
      -1,
      true,
    );
    open.value = withRepeat(
      withDelay(3100, withSequence(withTiming(0.12, { duration: 70 }), withTiming(1, { duration: 110 }))),
      -1,
    );
    return () => {
      cancelAnimation(bob);
      cancelAnimation(open);
      bob.value = 0;
      open.value = 1;
    };
  }, [busy, still, bob, open]);
  const reach = size * (busy ? 0.06 : 0.025);
  const body = useAnimatedStyle(() => ({
    transform: [{ translateY: bob.value * reach }, { rotate: `${bob.value * (busy ? 4 : 1.5)}deg` }],
  }));
  // Blinking squeezes the eyes toward the middle of the face, not of the picture.
  const middle = (faceY / 64 - 0.5) * size;
  const blink = useAnimatedStyle(() => ({
    transform: [{ translateY: middle * (1 - open.value) }, { scaleY: open.value }],
  }));
  return (
    <Animated.View style={[{ width: size, height: size }, body]}>
      <Svg width={size} height={size} viewBox="0 0 64 64">{children}</Svg>
      <Animated.View style={[StyleSheet.absoluteFill, blink]}>
        <Svg width={size} height={size} viewBox="0 0 64 64">{eyes}</Svg>
      </Animated.View>
    </Animated.View>
  );
}

