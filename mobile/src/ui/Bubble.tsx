import * as Clipboard from 'expo-clipboard';
import { memo, useMemo, useState, type ReactNode } from 'react';
import { ActivityIndicator, Image, Linking, Platform, Pressable, ScrollView, Text, View } from 'react-native';
import Animated, { useAnimatedStyle } from 'react-native-reanimated';
import Svg, { Path } from 'react-native-svg';
import { blocks, onlyEmoji, type Activity, type Line, type Span } from '../lib/protocol';
import { makeStyles, useLook, type Tones } from '../lib/theme';
import type { Dialogue } from '../lib/types';
import { Avatar } from './Avatar';
import { Icon } from './icons';
import { Flip, usePop, useSpring } from './motion';
import { T } from './text';
import { Working } from './native';

const ANDROID = Platform.OS === 'android';

function Spans({ spans, color, link }: { spans: Span[]; color: string; link: string }) {
  const { text } = useLook();
  const styles = useStyles();
  return (
    <Text style={[{ color }, text('body')]}>
      {spans.map((span, i) => {
        switch (span.kind) {
          case 'bold':
            return <Text key={i} style={text('body', 'ExtraBold')}>{span.text}</Text>;
          case 'code':
            return <Text key={i} style={styles.code}>{span.text}</Text>;
          case 'link':
            return (
              <Text
                key={i}
                accessibilityRole="link"
                style={{ color: link, textDecorationLine: 'underline' }}
                onPress={() => Linking.openURL(span.text).catch(() => {})}
              >
                {span.text}
              </Text>
            );
          default:
            return span.text;
        }
      })}
    </Text>
  );
}

function Content({ text, color, link }: { text: string; color: string; link: string }) {
  const { theme } = useLook();
  const styles = useStyles();
  const parsed = useMemo(() => blocks(text), [text]);
  return (
    <View style={{ gap: 7 }}>
      {parsed.map((block, i) =>
        block.kind === 'code' ? (
          <View key={i} style={styles.codeBlock}>
            <ScrollView horizontal style={{ flexGrow: 0 }} contentContainerStyle={{ padding: 12, paddingRight: 44 }}>
              <Text style={styles.codeText}>{block.text}</Text>
            </ScrollView>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Copy code"
              hitSlop={8}
              style={styles.copyCode}
              onPress={() => Clipboard.setStringAsync(block.text)}
            >
              <Icon name="copy" size={17} color={theme.muted} />
            </Pressable>
          </View>
        ) : block.kind === 'item' ? (
          <View key={i} style={{ flexDirection: 'row', gap: 8 }}>
            <T color={color} style={{ minWidth: 10 }}>{block.marker}</T>
            <View style={{ flexShrink: 1 }}><Spans spans={block.spans} color={color} link={link} /></View>
          </View>
        ) : (
          <Spans key={i} spans={block.spans} color={color} link={link} />
        ),
      )}
    </View>
  );
}

function Tools({ tools }: { tools: Activity[] }) {
  const { theme } = useLook();
  const styles = useStyles();
  const [open, setOpen] = useState(false);
  const running = tools.find((t) => !t.done);
  const failed = tools.filter((t) => t.done && !t.ok).length;
  const label = running
    ? running.summary || running.tool
    : tools.length === 1
      ? tools[0].summary || tools[0].tool
      : `${tools.length} actions${failed ? `, ${failed} failed` : ''}`;
  return (
    <View>
      <Pressable
        accessibilityRole="button"
        accessibilityState={{ expanded: open }}
        onPress={() => setOpen(!open)}
        style={styles.tools}
      >
        {running ? (
          <ActivityIndicator size={14} color={theme.secondary} />
        ) : (
          <Icon name={failed ? 'close' : 'check'} size={15} color={failed ? theme.red : theme.green} />
        )}
        <T size="small" color={theme.secondary} numberOfLines={1} style={{ flexShrink: 1 }}>{label}</T>
        <Flip open={open}><Icon name="down" size={15} color={theme.muted} /></Flip>
      </Pressable>
      {open && tools.map((tool, i) => (
        <View key={i} style={styles.tool}>
          <T size="tiny" color={tool.done && !tool.ok ? theme.red : theme.secondary}>
            {tool.connector}{tool.connector && tool.tool ? ' · ' : ''}{tool.tool}
          </T>
          <T size="small" color={theme.code} selectable>{tool.summary}</T>
        </View>
      ))}
    </View>
  );
}

function Exchange({ dialogue }: { dialogue: Dialogue }) {
  const { theme } = useLook();
  const styles = useStyles();
  const [open, setOpen] = useState(false);
  const messages = [dialogue.message, ...(dialogue.reply ? [dialogue.reply] : []), ...(dialogue.followups ?? [])];
  return (
    <View style={styles.exchange}>
      <Pressable
        accessibilityRole="button"
        accessibilityState={{ expanded: open }}
        onPress={() => setOpen(!open)}
        style={{ flexDirection: 'row', gap: 8, alignItems: 'center', minHeight: 28 }}
      >
        <Icon name="chat" size={16} color={theme.secondary} />
        <T size="small" color={theme.secondary} numberOfLines={1} style={{ flex: 1 }}>
          {dialogue.sender} and {dialogue.recipient} · {messages.length}
          {dialogue.interrupted ? ' · interrupted' : ''}
        </T>
        <Flip open={open}><Icon name="down" size={15} color={theme.muted} /></Flip>
      </Pressable>
      {open && messages.map((text, i) => (
        <View key={i} style={{ paddingTop: 8 }}>
          <T size="tiny" bold color={theme.muted}>{i % 2 ? dialogue.recipient : dialogue.sender}</T>
          <T size="small" selectable>{text}</T>
        </View>
      ))}
    </View>
  );
}

const ROUND = 24;
/** Between two bubbles of a group, and under a finger. */
const JOINED = 7;
const HELD = 14;

/**
 * The bubbles of one author form a group: the corners between them are tight, and the last one points
 * at who wrote it. The corners follow on a spring when the group grows or a finger holds the bubble.
 */
export function BubbleShape({ mine, tones, above, below, onLongPress, children }: {
  mine: boolean;
  tones: Tones;
  /** There is another bubble of the group above or below. */
  above?: boolean;
  below?: boolean;
  onLongPress?: () => void;
  children: ReactNode;
}) {
  const styles = useStyles();
  const [holding, setHolding] = useState(false);
  const held = useSpring(holding ? 1 : 0);
  const top = useSpring(above ? JOINED : ROUND);
  const tail = useSpring(below ? 0 : 1);
  const shape = useAnimatedStyle(() => {
    const at = (radius: number) => Math.max(0, radius + (HELD - radius) * held.value);
    const near = [at(top.value), Math.max(0, JOINED * (1 - tail.value))];
    const far = at(ROUND);
    const [left, right] = mine ? [[far, far], near] : [near, [far, far]];
    return {
      borderTopLeftRadius: left[0], borderBottomLeftRadius: left[1], borderTopRightRadius: right[0], borderBottomRightRadius: right[1],
      transform: [{ scale: 1 - 0.03 * held.value }],
    };
  });
  const point = useAnimatedStyle(() => ({ transform: [{ scale: Math.max(0, tail.value) }] }));
  const color = mine ? tones.mine : tones.bubble;
  return (
    <Animated.View style={[{ backgroundColor: color, transformOrigin: mine ? '100% 100%' : '0% 100%' }, shape]}>
      <Animated.View style={[styles.tail, mine ? { right: -TAIL } : { left: -TAIL }, { transformOrigin: mine ? '0% 100%' : '100% 100%' }, point]}>
        <Svg width={TAIL + 1} height={16} viewBox={`0 0 ${TAIL + 1} 16`}>
          <Path d={mine ? `M0 0H1C1 8 3 13 ${TAIL + 1} 16H0Z` : `M${TAIL + 1} 0H${TAIL}C${TAIL} 8 ${TAIL - 2} 13 0 16H${TAIL + 1}Z`} fill={color} />
        </Svg>
      </Animated.View>
      <Pressable
        disabled={!onLongPress}
        onLongPress={onLongPress}
        onPressIn={() => setHolding(true)}
        onPressOut={() => setHolding(false)}
        delayLongPress={280}
        accessibilityHint={onLongPress && 'Hold for more actions'}
        style={styles.bubble}
      >
        {children}
      </Pressable>
    </Animated.View>
  );
}
const TAIL = 8;

/** Who wrote the replies. */
export type Writer = { shape: string | null | undefined; color: string; id: string; index: number };

type Props = {
  line: Line;
  tones: Tones;
  writer: Writer;
  above: boolean;
  below: boolean;
  writing: boolean;
  showAuthor: boolean;
  /** Written just now, not loaded with the chat. */
  fresh: boolean;
  onHold: (line: Line) => void;
  onImage: (uri: string) => void;
};

export const Bubble = memo(function Bubble({ line, tones, writer, above, below, writing, showAuthor, fresh, onHold, onImage }: Props) {
  const { theme, tint } = useLook();
  const styles = useStyles();
  const mine = line.role === 'user';
  const entering = usePop();
  const color = mine ? tones.onMine : tones.onBubble;
  const text = line.content === '[Image]' && line.images.length ? '' : line.content;
  // A reply may still grow into a sentence.
  const large = !writing && onlyEmoji(text);
  const waiting = writing && !text && !line.tools.some((t) => !t.done);
  return (
    <Animated.View
      entering={fresh ? entering : undefined}
      style={[
        styles.line,
        mine ? { alignItems: 'flex-end', transformOrigin: '100% 100%' } : { alignItems: 'flex-start', transformOrigin: '0% 100%' },
        !mine && ANDROID && { paddingLeft: 14 + FACE + TAIL },
        above && { paddingTop: 1 },
        below && { paddingBottom: 1 },
      ]}
    >
      {showAuthor && !!line.author && !above && (
        <T size="tiny" color={theme.muted} style={{ marginHorizontal: 12 }}>{line.author}</T>
      )}
      {!!line.routine && (
        <T size="tiny" color={line.routine.failed ? theme.red : theme.muted} style={{ marginHorizontal: 12 }}>
          Routine · {line.routine.title}
        </T>
      )}
      {line.tools.length > 0 && <Tools tools={line.tools} />}
      {!!line.dialogue && <Exchange dialogue={line.dialogue} />}
      {line.images.length > 0 && (
        <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 6, justifyContent: mine ? 'flex-end' : 'flex-start' }}>
          {line.images.map((image, i) => {
            const uri = `data:${image.mime_type};base64,${image.data_base64}`;
            return (
              <Pressable key={i} accessibilityRole="imagebutton" accessibilityLabel={image.name} onPress={() => onImage(uri)}>
                <Image source={{ uri }} style={line.images.length === 1 ? styles.image : styles.smallImage} />
              </Pressable>
            );
          })}
        </View>
      )}
      {(!!text || waiting) && (
        <View style={{ maxWidth: mine || !ANDROID ? '88%' : '96%' }}>
          {/* The last message of a group has the face of the bot next to it. */}
          {!mine && ANDROID && !below && (
            <View style={styles.face}><Avatar {...writer} size={FACE} busy={writing} /></View>
          )}
          {large ? (
            <Pressable onLongPress={() => onHold(line)} delayLongPress={280} accessibilityHint="Hold for more actions">
              <T size="emoji" bold color={mine ? tones.mine : tones.text}>{text.trim()}</T>
            </Pressable>
          ) : (
            <BubbleShape mine={mine} tones={tones} above={above} below={below} onLongPress={() => onHold(line)}>
              {waiting ? (
                <View accessibilityLabel="Thinking"><Working color={tones.mine} size={36} /></View>
              ) : (
                <Content text={text} color={color} link={mine ? color : tint(theme.blue)} />
              )}
            </BubbleShape>
          )}
        </View>
      )}
      {line.reactions.length > 0 && (
        <View style={[styles.reactions, { borderColor: tones.panel }]}><T size="small">{line.reactions.join(' ')}</T></View>
      )}
    </Animated.View>
  );
});

/** The size of the face next to a reply. */
const FACE = 32;

const MONO = Platform.select({ ios: 'Menlo', default: 'monospace' });

/** Letters of the same width look larger than the text around them. */
const mono = ({ fontSize, lineHeight }: { fontSize: number; lineHeight: number }) => ({
  fontFamily: MONO, fontSize: fontSize * 0.92, lineHeight,
});

const useStyles = makeStyles(({ theme, text, dark }) => ({
  line: { paddingHorizontal: 16, paddingVertical: 5, gap: 5, width: '100%' },
  bubble: { paddingHorizontal: 16, paddingVertical: 10 },
  tail: { position: 'absolute', bottom: 0 },
  face: { position: 'absolute', left: -(FACE + TAIL + 2), bottom: 0 },
  code: { ...mono(text('body')), backgroundColor: dark ? '#00000038' : '#0000001a' },
  codeBlock: { backgroundColor: theme.codeBg, borderRadius: 12, borderWidth: 1, borderColor: theme.border },
  codeText: { ...mono(text('small')), color: theme.code },
  copyCode: { position: 'absolute', right: 8, top: 8, padding: 4, backgroundColor: theme.codeBg, borderRadius: 8 },
  tools: { flexDirection: 'row', alignItems: 'center', gap: 7, paddingHorizontal: 10, minHeight: 30, maxWidth: '88%' },
  tool: { marginLeft: 16, paddingLeft: 12, paddingVertical: 4, borderLeftWidth: 1, borderColor: theme.borderStrong },
  exchange: {
    width: '88%', backgroundColor: theme.recessed, borderColor: theme.border, borderWidth: 1,
    borderRadius: 16, padding: 10,
  },
  image: { width: 240, height: 240, borderRadius: 18, backgroundColor: theme.card },
  smallImage: { width: 116, height: 116, borderRadius: 14, backgroundColor: theme.card },
  reactions: {
    marginTop: -10, marginHorizontal: 10, backgroundColor: theme.raised, borderRadius: 12,
    paddingHorizontal: 7, paddingVertical: 2, borderWidth: 2,
  },
}));
