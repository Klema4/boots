import * as Clipboard from 'expo-clipboard';
import { memo, useMemo, useState } from 'react';
import { ActivityIndicator, Image, Linking, Platform, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { blocks, type Activity, type Line, type Span } from '../lib/protocol';
import { font } from '../lib/fonts';
import { theme, tint, type Tones } from '../lib/theme';
import type { Dialogue } from '../lib/types';
import { Icon } from './icons';
import { T } from './kit';
import { Working } from './native';

function Spans({ spans, color, link }: { spans: Span[]; color: string; link: string }) {
  return (
    <Text style={{ color, ...font('Regular'), fontSize: 16, lineHeight: 23 }}>
      {spans.map((span, i) => {
        switch (span.kind) {
          case 'bold':
            return <Text key={i} style={font('ExtraBold')}>{span.text}</Text>;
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
            <Text style={{ color, ...font('Regular'), fontSize: 16, lineHeight: 23, minWidth: 10 }}>{block.marker}</Text>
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
        <View style={{ transform: [{ rotate: open ? '180deg' : '0deg' }] }}>
          <Icon name="down" size={15} color={theme.muted} />
        </View>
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
        <Icon name={open ? 'down' : 'next'} size={15} color={theme.muted} />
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

type Props = {
  line: Line;
  tones: Tones;
  writing: boolean;
  showAuthor: boolean;
  onHold: (line: Line) => void;
  onImage: (uri: string) => void;
};

export const Bubble = memo(function Bubble({ line, tones, writing, showAuthor, onHold, onImage }: Props) {
  const mine = line.role === 'user';
  const color = mine ? tones.onMine : tones.onBubble;
  const text = line.content === '[Image]' && line.images.length ? '' : line.content;
  const waiting = writing && !text && !line.tools.some((t) => !t.done);
  return (
    <View style={[styles.line, { alignItems: mine ? 'flex-end' : 'flex-start' }]}>
      {showAuthor && !!line.author && (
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
        <Pressable
          onLongPress={() => onHold(line)}
          delayLongPress={280}
          accessibilityHint="Hold for more actions"
          style={[
            styles.bubble,
            mine
              ? { backgroundColor: tones.mine, borderBottomRightRadius: 6 }
              : { backgroundColor: tones.bubble, borderBottomLeftRadius: 6 },
          ]}
        >
          {waiting ? (
            <View accessibilityLabel="Thinking"><Working color={tones.mine} size={36} /></View>
          ) : (
            <Content text={text} color={color} link={mine ? color : tint(theme.blue)} />
          )}
        </Pressable>
      )}
      {line.reactions.length > 0 && (
        <View style={[styles.reactions, { borderColor: tones.panel }]}><Text style={{ fontSize: 14 }}>{line.reactions.join(' ')}</Text></View>
      )}
    </View>
  );
});

const MONO = Platform.select({ ios: 'Menlo', default: 'monospace' });

const styles = StyleSheet.create({
  line: { paddingHorizontal: 12, paddingVertical: 4, gap: 5, width: '100%' },
  bubble: { maxWidth: '88%', borderRadius: 24, paddingHorizontal: 16, paddingVertical: 10 },
  code: { fontFamily: MONO, fontSize: 14, backgroundColor: '#00000038' },
  codeBlock: { backgroundColor: theme.codeBg, borderRadius: 12, borderWidth: 1, borderColor: theme.border },
  codeText: { fontFamily: MONO, fontSize: 13, lineHeight: 19, color: theme.code },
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
});
