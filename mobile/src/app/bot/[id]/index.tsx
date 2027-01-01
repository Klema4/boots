import * as Clipboard from 'expo-clipboard';
import * as Haptics from 'expo-haptics';
import * as ImagePicker from 'expo-image-picker';
import { router, useLocalSearchParams } from 'expo-router';
import { useCallback, useEffect, useMemo, useRef, useState, type ComponentRef } from 'react';
import { FlatList, Image, Pressable, ScrollView, TextInput, View } from 'react-native';
import { KeyboardAvoidingView } from 'react-native-keyboard-controller';
import Animated from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { needsProvider, routeName } from '../../../lib/models';
import { useSelection } from '../../../lib/selection';
import { useChat } from '../../../lib/chat';
import { activity, plain, splitQuote, together, withQuote, type Line } from '../../../lib/protocol';
import { message, useApi, useResource } from '../../../lib/session';
import { botColor, makeStyles, useLook, type Tones } from '../../../lib/theme';
import { shortTime } from '../../../lib/time';
import type { Picture, Question } from '../../../lib/types';
import { Avatar } from '../../../ui/Avatar';
import { Vault } from '../../../ui/Vault';
import { Bubble } from '../../../ui/Bubble';
import { ChatHeader, useChatInset } from '../../../ui/ChatHeader';
import { Icon } from '../../../ui/icons';
import { PhotoViewer } from '../../../ui/PhotoViewer';
import { Appear, useEntrance } from '../../../ui/motion';
import { FLOATING_BARS, Glass, useSideInsets } from '../../../ui/native';
import { Button, Header, IconButton, Loading, Notice, useUi } from '../../../ui/kit';
import { T } from '../../../ui/text';

const REACTIONS = ['👍', '❤️', '👎', '😂', '🎉'];
const MAX_IMAGES = 4;
const BUTTON = FLOATING_BARS ? 44 : 48;
/** The space between the message field and the system bar or home indicator. */
const LIFT = FLOATING_BARS ? 6 : 16;
const KEEP_PLACE = { minIndexForVisible: 1 };
const MAX_IMAGE_BYTES = 5 * 1024 * 1024;

export default function Chat() {
  const { id, session: wanted } = useLocalSearchParams<{ id: string; session?: string }>();
  const api = useApi();
  const ui = useUi();
  const { theme, tint, tones, scheme } = useLook();
  const styles = useStyles();
  const insets = useSafeAreaInsets();
  const sides = useSideInsets();
  const bottom = insets.bottom + LIFT;
  const bots = useResource('bots', api.bots, ['bots']);
  const index = bots.data?.findIndex((b) => b.id === id) ?? -1;
  const bot = bots.data?.[index];
  const color = botColor(bot, index);
  const sessions = useResource(`sessions:${id}`, () => api.sessions(id), ['chat']);
  const [picked, setPicked] = useState<string | undefined>(wanted);
  const [creating, setCreating] = useState(false);
  const t = tones(color);
  const session = picked ?? sessions.data?.[0]?.id;
  const chat = useChat(session, ui.toast);
  const { route, select } = useSelection(id, !!bot?.owned && !bot.shared);
  const providers = useResource('providers', api.providers, ['providers']);
  const missing = needsProvider(route, providers.data) || (route?.source === 'personal' && (!bot?.owned || bot.shared === true));
  const modelLabel = missing ? 'Choose a provider' : routeName(route, providers.data);
  const chooseModel = () => router.push({ pathname: '/models', params: { bot: id } });
  const [text, setText] = useState('');
  const headerInset = useChatInset();
  const [barHeight, setBarHeight] = useState(0);
  const [images, setImages] = useState<Picture[]>([]);
  const [chosen, setChosen] = useState<string[]>([]);
  const [preview, setPreview] = useState<string | null>(null);
  const [quoted, setQuoted] = useState<Line | null>(null);
  const field = useRef<ComponentRef<typeof TextInput>>(null);
  const reply = useCallback((line: Line) => {
    setQuoted(line);
    field.current?.focus();
  }, []);
  useEffect(() => setQuoted(null), [session]);

  const start = useCallback(async () => {
    setCreating(true);
    await ui.attempt(async () => {
      const created = await api.createSession(id);
      setPicked(created.session_id);
      sessions.reload();
    });
    setCreating(false);
  }, [api, id, sessions.reload, ui]);

  // A chat deleted elsewhere, or a bot without any chat yet.
  useEffect(() => {
    if (!sessions.data || creating) return;
    if (!sessions.data.length && !picked) start();
  }, [sessions.data, creating, picked, start]);

  const shape = bot?.avatar_shape;
  const writer = useMemo(() => ({ shape, color, id, index }), [shape, color, id, index]);

  const last = chat.lines?.[chat.lines.length - 1];
  const [vault, setVault] = useState<{ title?: string; password?: boolean; seq?: number } | null>(null);
  useEffect(() => setVault(null), [session, bot?.shared]);
  const question = !chat.replying && last?.role === 'assistant' ? last.question : null;
  useEffect(() => setChosen([]), [last?.seq]);

  // Someone reading older messages keeps their place when a new one comes. Otherwise the end stays in view.
  const list = useRef<ComponentRef<typeof FlatList<Line>>>(null);
  const dragged = useRef(false);
  const [reading, setReading] = useState(false);
  const toEnd = () => {
    dragged.current = false;
    setReading(false);
    list.current?.scrollToOffset({ offset: 0, animated: true });
  };

  const submit = async (answer?: string) => {
    const typed = text.trim();
    const parts = answer !== undefined ? [answer] : [...chosen, typed];
    const outgoing = parts.filter(Boolean).join('\n');
    if ((!outgoing && !images.length) || chat.replying) return;
    if (missing) {
      chooseModel();
      return;
    }
    if (route?.source === 'desktop' && route.provider === 'Antigravity' && images.length) {
      ui.toast('Antigravity supports text only. Remove photos or choose another model.');
      return;
    }
    void select(route).catch(() => ui.toast('Could not remember this provider.'));
    Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Light).catch(() => {});
    const attached = images;
    const answered = quoted;
    setText('');
    setQuoted(null);
    setImages([]);
    setChosen([]);
    toEnd();
    if (!(await chat.send(answered ? withQuote(quotable(answered), outgoing) : outgoing, attached, route))) {
      // Do not lose what was typed, unless something new has been written since.
      setText((current) => current || outgoing);
      setImages((current) => (current.length ? current : attached));
      setQuoted((current) => current ?? answered);
    }
  };

  const attach = async (camera: boolean) => {
    if (camera && !(await ImagePicker.requestCameraPermissionsAsync()).granted) {
      ui.toast('Allow the camera in system settings to take a photo.');
      return;
    }
    const options: ImagePicker.ImagePickerOptions = {
      mediaTypes: ['images'], base64: true, quality: 0.6, exif: false,
      allowsMultipleSelection: !camera, selectionLimit: MAX_IMAGES - images.length,
    };
    const result = camera
      ? await ImagePicker.launchCameraAsync(options)
      : await ImagePicker.launchImageLibraryAsync(options);
    if (result.canceled) return;
    const added = result.assets.flatMap((asset, i): Picture[] => {
      const type = asset.mimeType ?? 'image/jpeg';
      const data = asset.base64;
      if (!data || !/^image\/(png|jpeg|webp|gif)$/.test(type) || data.length * 0.75 > MAX_IMAGE_BYTES) return [];
      return [{ name: asset.fileName ?? `photo-${i + 1}.jpg`, mime_type: type, data_base64: data }];
    });
    if (added.length < result.assets.length) ui.toast('Some images are too large or in an unsupported format.');
    setImages((current) => [...current, ...added].slice(0, MAX_IMAGES));
  };

  const pick = (camera: boolean) => attach(camera).catch((e) => ui.toast(message(e)));

  const hold = useCallback(
    (line: Line) => {
      Haptics.selectionAsync().catch(() => {});
      ui.sheet(
        undefined,
        [
          { label: 'Reply', icon: 'reply', onPress: () => reply(line) },
          {
            label: 'Copy', icon: 'copy',
            onPress: () => Clipboard.setStringAsync(line.role === 'user' ? splitQuote(line.content).text : line.content).then(() => ui.toast('Copied')),
          },
        ],
        REACTIONS.map((emoji) => ({
          emoji, selected: line.reactions.includes(emoji), onPress: () => chat.react(line.seq, emoji, route, !missing),
        })),
      );
    },
    [chat.react, reply, route, missing, ui],
  );

  const history = () =>
    ui.sheet('Chats', [
      { label: 'New chat', icon: 'plus', tile: true, onPress: start },
      ...(sessions.data ?? []).map((s) => ({
        label: s.title || 'New chat',
        hint: s.last_message_at ? shortTime(s.last_message_at) : 'No messages yet',
        selected: s.id === session,
        icon: 'chat' as const,
        onPress: () => setPicked(s.id),
      })),
      ...(session ? [{
        label: 'Delete this chat', icon: 'trash' as const, danger: true,
        onPress: () => ui.confirm('Delete this chat and its messages?', 'Delete chat', () => ui.attempt(async () => {
          await api.deleteSession(session);
          const rest = (await api.sessions(id)).filter((s) => s.id !== session);
          sessions.reload();
          if (rest.length) setPicked(rest[0].id);
          else await start();
        })),
      }] : []),
    ]);

  const data = useMemo(() => chat.lines && [...chat.lines].reverse(), [chat.lines]);
  // Messages above this one were loaded, the rest are new.
  const loaded = useRef({ session, seq: Infinity });
  if (loaded.current.session !== session || (data && loaded.current.seq === Infinity)) {
    loaded.current = { session, seq: data ? data[0]?.seq ?? 0 : Infinity };
  }
  const canSend = !!(text.trim() || images.length || chosen.length);
  const attachButton = (
    <IconButton
      icon="plus"
      label="Add"
      color={t.text}
      background={FLOATING_BARS ? theme.card : undefined}
      onPress={() =>
        ui.sheet(undefined, [
          ...(images.length >= MAX_IMAGES ? [] : [
            { label: 'Photos', icon: 'image' as const, tile: true, onPress: () => pick(false) },
            { label: 'Camera', icon: 'camera' as const, tile: true, onPress: () => pick(true) },
          ]),
          { label: 'Models', hint: modelLabel, icon: 'gear', onPress: chooseModel },
          { label: 'New chat', hint: 'Start over with a clean slate', icon: 'chat', onPress: start },
          ...(bot?.owned ? [
            { label: 'Memories', hint: `What ${bot.name} remembers`, icon: 'brain' as const, onPress: () => router.push(`/bot/${id}/memories`) },
          ] : []),
          ...(bot?.owned && !bot.shared ? [
            { label: 'Vault', hint: 'Passwords and API keys', icon: 'vault' as const, onPress: () => setVault({}) },
            { label: 'Computer', hint: `See what ${bot.name} is doing`, icon: 'computer' as const, onPress: () => router.push(`/bot/${id}/computer`) },
          ] : []),
        ])
      }
    />
  );

  if (bots.data && !bot) {
    return (
      <View style={{ flex: 1, paddingTop: headerInset }}>
        <Header title="" />
        <Notice>This bot is no longer available.</Notice>
      </View>
    );
  }
  return (
    <View style={{ flex: 1, backgroundColor: t.top }}>
      <ChatHeader
        tones={t}
        name={bot?.name ?? ''}
        activity={activity(last, chat.replying)}
        avatar={(size) => (
          <Avatar shape={bot?.avatar_shape} color={color} id={id} index={index} size={size} alive busy={chat.replying} />
        )}
        onOpen={bot?.owned ? () => router.push(`/bot/${id}/edit`) : undefined}
        right={
          <>
            {bot?.owned && !bot.shared && (
              <IconButton icon="computer" label="Computer" color={t.text} background={FLOATING_BARS ? undefined : t.deep} onPress={() => router.push(`/bot/${id}/computer`)} />
            )}
            <IconButton icon="history" label="Chats" color={t.text} background={FLOATING_BARS ? undefined : t.deep} onPress={history} />
          </>
        }
      />
      {/* With the keyboard open, the space for the home indicator is not needed. */}
      <KeyboardAvoidingView behavior="padding" keyboardVerticalOffset={12 - bottom} style={[{ flex: 1, backgroundColor: t.panel, paddingLeft: sides.left, paddingRight: sides.right }, !FLOATING_BARS && styles.panel]}>
        {data ? (
          <FlatList
            ref={list}
            inverted
            data={data}
            keyExtractor={(line) => line.key}
            onEndReached={chat.loadOlder}
            onEndReachedThreshold={0.6}
            keyboardShouldPersistTaps="handled"
            keyboardDismissMode="interactive"
            initialNumToRender={14}
            windowSize={9}
            maintainVisibleContentPosition={reading ? KEEP_PLACE : undefined}
            onScrollBeginDrag={() => (dragged.current = true)}
            onScroll={({ nativeEvent }) => {
              const away = nativeEvent.contentOffset.y > 60;
              if (!away) dragged.current = false;
              setReading(away && (reading || dragged.current));
            }}
            scrollEventThrottle={32}
            // The list is upside down, so its top is at the message field.
            style={{ marginBottom: -barHeight }}
            contentContainerStyle={{ paddingBottom: 10 + headerInset, paddingTop: 10 + barHeight }}
            ListFooterComponent={chat.hasMore ? <Loading color={t.mine} /> : undefined}
            renderItem={({ item, index: row }) => (
              <Bubble
                line={item}
                onVault={row === 0 && !chat.replying && bot?.owned && !bot.shared
                  ? (call) => setVault({ title: call.summary, password: call.tool === 'request_password', seq: item.seq })
                  : undefined}
                tones={t}
                writer={writer}
                above={together(data[row + 1], item)}
                below={together(item, data[row - 1])}
                writing={row === 0 && chat.replying && item.role === 'assistant'}
                showAuthor={!!bot?.shared && item.role === 'user'}
                fresh={item.seq > loaded.current.seq}
                onHold={hold}
                onReply={reply}
                onImage={setPreview}
              />
            )}
          />
        ) : (
          <View style={{ flex: 1, paddingTop: headerInset }}><Loading color={t.mine} /></View>
        )}
        <View onLayout={({ nativeEvent }) => FLOATING_BARS && setBarHeight(nativeEvent.layout.height)}>
        {question && (
          <Choices question={question} chosen={chosen} tones={t} onChange={setChosen} onAnswer={submit} />
        )}
        {quoted && (
          <Quoted
            name={quoted.role === 'assistant' ? bot?.name ?? '' : quoted.author ?? 'yourself'}
            text={plain(quotable(quoted))}
            tones={t}
            onClose={() => setQuoted(null)}
          />
        )}
        {images.length > 0 && (
          <ScrollView horizontal style={{ flexGrow: 0 }} contentContainerStyle={{ gap: 8, paddingHorizontal: 14, paddingTop: 8 }}>
            {images.map((image, i) => (
              <View key={i}>
                <Pressable accessibilityRole="imagebutton" accessibilityLabel={image.name} onPress={() => setPreview(dataUri(image))}>
                  <Image source={{ uri: dataUri(image) }} style={styles.attachment} />
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={`Remove ${image.name}`}
                  hitSlop={8}
                  onPress={() => setImages(images.filter((_, n) => n !== i))}
                  style={styles.remove}
                >
                  <Icon name="close" size={13} color="#ffffff" />
                </Pressable>
              </View>
            ))}
          </ScrollView>
        )}
        {(route || missing) && (
          <Pressable onPress={chooseModel} accessibilityRole="button" accessibilityLabel="Choose model"
            style={{ alignSelf: 'center', maxWidth: '90%', flexDirection: 'row', alignItems: 'center', gap: 6,
              backgroundColor: t.top, borderRadius: 16, paddingHorizontal: 12, paddingVertical: 6, marginTop: 6 }}>
            <T size="small" color={t.text} numberOfLines={1} style={{ flexShrink: 1 }}>{modelLabel}</T>
            <Icon name="down" color={t.text} size={14} />
          </Pressable>
        )}
        <View style={[styles.composer, { paddingBottom: bottom }]}>
          {FLOATING_BARS && attachButton}
          <Glass style={[styles.field, !FLOATING_BARS && { backgroundColor: t.top }]}>
            {!FLOATING_BARS && attachButton}
            <TextInput
              ref={field}
              accessibilityLabel="Message"
              multiline
              submitBehavior="newline"
              value={text}
              onChangeText={setText}
              placeholder={question ? 'Or type your answer' : `Message ${bot?.name ?? ''}`}
              placeholderTextColor={FLOATING_BARS ? theme.muted : t.secondary}
              selectionColor={FLOATING_BARS ? tint(color) : t.text}
              keyboardAppearance={scheme}
              style={styles.input}
            />
          </Glass>
          {/* On Android the field takes the whole width until there is something to send. */}
          <Appear on={FLOATING_BARS || chat.replying || canSend} width={FLOATING_BARS ? BUTTON : 60} gap={8}>
            <IconButton
              main
              icon={chat.replying ? 'stop' : 'send'}
              label={chat.replying ? 'Stop' : 'Send'}
              disabled={!chat.replying && (!canSend || !session)}
              color={chat.replying || canSend ? t.onMine : theme.secondary}
              background={chat.replying || canSend ? t.mine : theme.card}
              onPress={() => (chat.replying ? chat.stop() : submit())}
            />
          </Appear>
        </View>
        </View>
      </KeyboardAvoidingView>
      {headerInset > 0 && (
        // iOS does not fade an upside down list under its bar.
        <View pointerEvents="none" style={[styles.fade, { height: headerInset + 12 }]} />
      )}
      {vault && bot?.owned && !bot.shared && (
        <Vault bot={id} request={vault} close={(resume) => {
          setVault(null);
          if (resume && last?.seq === vault.seq && !chat.replying) {
            void chat.send('The requested credential is ready in Vault. Continue the task.', []);
          }
        }} />
      )}
      <PhotoViewer uri={preview} onClose={() => setPreview(null)} />
    </View>
  );
}

const dataUri = (image: Picture) => `data:${image.mime_type};base64,${image.data_base64}`;

/** The words of a message to quote. A photo may have none. */
const quotable = (line: Line) => {
  const { text } = line.role === 'user' ? splitQuote(line.content) : { text: line.content };
  return !text.trim() || text === '[Image]' ? 'Photo' : text;
};

function Quoted({ name, text, tones, onClose }: { name: string; text: string; tones: Tones; onClose: () => void }) {
  const { theme } = useLook();
  const styles = useStyles();
  const { entering, exiting } = useEntrance();
  return (
    <Animated.View entering={entering} exiting={exiting} style={styles.quotedPlace}>
      <Glass style={[styles.quoted, !FLOATING_BARS && { backgroundColor: tones.bubble }]}>
        <Icon name="reply" size={20} color={FLOATING_BARS ? theme.secondary : tones.onBubble} />
        <View style={{ flex: 1 }}>
          <T size="tiny" bold color={FLOATING_BARS ? theme.text : tones.onBubble} numberOfLines={1}>Reply to {name}</T>
          <T size="small" color={FLOATING_BARS ? theme.secondary : tones.onBubble} numberOfLines={1}>{text.replace(/\s+/g, ' ')}</T>
        </View>
        <Pressable accessibilityRole="button" accessibilityLabel="Cancel reply" hitSlop={10} onPress={onClose} style={{ padding: 6 }}>
          <Icon name="close" size={18} color={FLOATING_BARS ? theme.secondary : tones.onBubble} />
        </Pressable>
      </Glass>
    </Animated.View>
  );
}

function Choices({
  question, chosen, tones, onChange, onAnswer,
}: {
  question: Question;
  chosen: string[];
  tones: Tones;
  onChange: (chosen: string[]) => void;
  onAnswer: (answer: string) => void;
}) {
  const styles = useStyles();
  return (
    <View style={styles.choices}>
      {question.options.map((option) => {
        const on = chosen.includes(option);
        return (
          <Button
            key={option}
            wide={false}
            label={option}
            kind={on ? 'filled' : 'plain'}
            color={tones.mine}
            tones={tones}
            icon={on ? 'check' : undefined}
            selected={on}
            onPress={() =>
              question.multiple
                ? onChange(on ? chosen.filter((o) => o !== option) : question.options.filter((o) => o === option || chosen.includes(o)))
                : onAnswer(option)
            }
          />
        );
      })}
    </View>
  );
}

const useStyles = makeStyles(({ theme, text }) => ({
  fade: {
    position: 'absolute', top: 0, left: 0, right: 0,
    backgroundImage: `linear-gradient(${theme.bg} 0%, ${theme.bg}e6 60%, ${theme.bg}00 100%)`,
  },
  panel: { borderTopLeftRadius: 32, borderTopRightRadius: 32, overflow: 'hidden' },
  composer: { flexDirection: 'row', alignItems: 'flex-end', gap: 8, paddingHorizontal: FLOATING_BARS ? 10 : 12, paddingTop: 8 },
  // The height of the buttons beside it.
  field: FLOATING_BARS
    ? { flex: 1, borderRadius: 26 }
    : { flex: 1, flexDirection: 'row', alignItems: 'flex-end', borderRadius: 28, padding: 4 },
  input: {
    flex: FLOATING_BARS ? undefined : 1,
    minHeight: BUTTON, maxHeight: 160, color: theme.text, ...text('body'),
    paddingLeft: FLOATING_BARS ? 18 : 4, paddingRight: 18, paddingVertical: Math.max(8, (BUTTON - text('body').lineHeight) / 2),
  },
  attachment: { width: 72, height: 72, borderRadius: 14 },
  remove: {
    position: 'absolute', right: 4, top: 4, width: 22, height: 22, borderRadius: 11,
    backgroundColor: '#000000b0', alignItems: 'center', justifyContent: 'center',
  },
  quotedPlace: { paddingHorizontal: FLOATING_BARS ? 10 : 12, paddingTop: 8 },
  quoted: { flexDirection: 'row', alignItems: 'center', gap: 12, borderRadius: 22, paddingLeft: 16, paddingRight: 8, paddingVertical: 8 },
  choices: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, paddingHorizontal: 14, paddingTop: 8 },
}));
