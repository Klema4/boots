import * as Clipboard from 'expo-clipboard';
import * as Haptics from 'expo-haptics';
import * as ImagePicker from 'expo-image-picker';
import { router, useLocalSearchParams } from 'expo-router';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { FlatList, Image, Modal, Pressable, ScrollView, StyleSheet, TextInput, View } from 'react-native';
import { KeyboardAvoidingView } from 'react-native-keyboard-controller';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { useChat } from '../../../lib/chat';
import type { Line } from '../../../lib/protocol';
import { message, useApi, useResource } from '../../../lib/session';
import { botColor, inkOn, theme, tint } from '../../../lib/theme';
import type { Picture, Question } from '../../../lib/types';
import { Avatar } from '../../../ui/Avatar';
import { Bubble } from '../../../ui/Bubble';
import { Icon } from '../../../ui/icons';
import { FLOATING_BARS, Glass } from '../../../ui/native';
import { Button, Header, IconButton, Loading, Notice, useHeaderInset, useUi } from '../../../ui/kit';

const REACTIONS = ['👍', '❤️', '👎', '😂', '🎉'];
const MAX_IMAGES = 4;
const BUTTON = FLOATING_BARS ? 44 : 48;
const MAX_IMAGE_BYTES = 5 * 1024 * 1024;

export default function Chat() {
  const { id, session: wanted } = useLocalSearchParams<{ id: string; session?: string }>();
  const api = useApi();
  const ui = useUi();
  const insets = useSafeAreaInsets();
  const bots = useResource('bots', api.bots, ['bots']);
  const index = bots.data?.findIndex((b) => b.id === id) ?? -1;
  const bot = bots.data?.[index];
  const color = botColor(bot, index);
  const sessions = useResource(`sessions:${id}`, () => api.sessions(id), ['chat']);
  const [picked, setPicked] = useState<string | undefined>(wanted);
  const [creating, setCreating] = useState(false);
  const session = picked ?? sessions.data?.[0]?.id;
  const chat = useChat(session, ui.toast);
  const [text, setText] = useState('');
  const headerInset = useHeaderInset();
  const [barHeight, setBarHeight] = useState(0);
  const [images, setImages] = useState<Picture[]>([]);
  const [chosen, setChosen] = useState<string[]>([]);
  const [preview, setPreview] = useState<string | null>(null);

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

  const last = chat.lines?.[chat.lines.length - 1];
  const question = !chat.replying && last?.role === 'assistant' ? last.question : null;
  useEffect(() => setChosen([]), [last?.seq]);

  const submit = async (answer?: string) => {
    const typed = text.trim();
    const parts = answer !== undefined ? [answer] : [...chosen, typed];
    const outgoing = parts.filter(Boolean).join('\n');
    if ((!outgoing && !images.length) || chat.replying) return;
    Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Light).catch(() => {});
    const attached = images;
    setText('');
    setImages([]);
    setChosen([]);
    if (!(await chat.send(outgoing, attached))) {
      // Do not lose what was typed, unless something new has been written since.
      setText((current) => current || outgoing);
      setImages((current) => (current.length ? current : attached));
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

  const hold = useCallback(
    (line: Line) => {
      Haptics.selectionAsync().catch(() => {});
      ui.sheet(
        undefined,
        [
          {
            label: 'Copy', icon: 'copy',
            onPress: () => Clipboard.setStringAsync(line.content).then(() => ui.toast('Copied')),
          },
        ],
        REACTIONS.map((emoji) => ({
          emoji, selected: line.reactions.includes(emoji), onPress: () => chat.react(line.seq, emoji),
        })),
      );
    },
    [chat.react, ui],
  );

  const history = () =>
    ui.sheet('Chats', [
      { label: 'New chat', icon: 'plus', onPress: start },
      ...(sessions.data ?? []).map((s) => ({
        label: `${s.title || 'New chat'}${s.id === session ? '  ✓' : ''}`,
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
  const title = sessions.data?.find((s) => s.id === session)?.title;
  const canSend = !!(text.trim() || images.length || chosen.length);

  if (bots.data && !bot) {
    return (
      <View style={{ flex: 1, paddingTop: headerInset }}>
        <Header title="" />
        <Notice>This bot is no longer available.</Notice>
      </View>
    );
  }
  return (
    <View style={{ flex: 1, backgroundColor: theme.bg }}>
      <Header
        title={bot?.name ?? ''}
        subtitle={title ?? undefined}
        left={
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Bot settings"
            disabled={!bot?.owned}
            onPress={() => router.push(`/bot/${id}/edit`)}
          >
            <Avatar shape={bot?.avatar_shape} color={color} id={id} index={index} size={38} alive busy={chat.replying} />
          </Pressable>
        }
        right={
          <>
            {bot?.owned && !bot.shared && (
              <IconButton icon="computer" label="Computer" onPress={() => router.push(`/bot/${id}/computer`)} />
            )}
            <IconButton icon="history" label="Chats" onPress={history} />
          </>
        }
      />
      {/* With the keyboard open, the space for the home indicator is not needed. */}
      <KeyboardAvoidingView behavior="padding" keyboardVerticalOffset={10 - Math.max(insets.bottom, 10)} style={{ flex: 1 }}>
        {data ? (
          <FlatList
            inverted
            data={data}
            keyExtractor={(line) => line.key}
            onEndReached={chat.loadOlder}
            onEndReachedThreshold={0.6}
            keyboardShouldPersistTaps="handled"
            keyboardDismissMode="interactive"
            initialNumToRender={14}
            windowSize={9}
            maintainVisibleContentPosition={{ minIndexForVisible: 1, autoscrollToTopThreshold: 60 }}
            // The list is upside down, so its top is at the message field.
            style={{ marginBottom: -barHeight }}
            contentContainerStyle={{ paddingBottom: 10 + headerInset, paddingTop: 10 + barHeight }}
            ListFooterComponent={chat.hasMore ? <Loading /> : undefined}
            renderItem={({ item, index: row }) => (
              <Bubble
                line={item}
                accent={color}
                writing={row === 0 && chat.replying && item.role === 'assistant'}
                showAuthor={!!bot?.shared && item.role === 'user'}
                onHold={hold}
                onImage={setPreview}
              />
            )}
          />
        ) : (
          <View style={{ flex: 1, paddingTop: headerInset }}><Loading /></View>
        )}
        <View onLayout={({ nativeEvent }) => FLOATING_BARS && setBarHeight(nativeEvent.layout.height)}>
        {chat.replying && last?.role === 'user' && <Notice>Writing a reply…</Notice>}
        {question && (
          <Choices question={question} chosen={chosen} color={color} onChange={setChosen} onAnswer={submit} />
        )}
        {images.length > 0 && (
          <ScrollView horizontal style={{ flexGrow: 0 }} contentContainerStyle={{ gap: 8, paddingHorizontal: 14, paddingTop: 8 }}>
            {images.map((image, i) => (
              <Pressable
                key={i}
                accessibilityRole="button"
                accessibilityLabel={`Remove ${image.name}`}
                onPress={() => setImages(images.filter((_, n) => n !== i))}
              >
                <Image source={{ uri: `data:${image.mime_type};base64,${image.data_base64}` }} style={styles.attachment} />
                <View style={styles.remove}><Icon name="close" size={13} /></View>
              </Pressable>
            ))}
          </ScrollView>
        )}
        <View style={[styles.composer, { paddingBottom: Math.max(insets.bottom, 10) }]}>
          <IconButton
            icon="plus"
            label="Attach a photo"
            background={theme.card}
            disabled={images.length >= MAX_IMAGES}
            onPress={() =>
              ui.sheet(undefined, [
                { label: 'Photos', icon: 'image', onPress: () => attach(false).catch((e) => ui.toast(message(e))) },
                { label: 'Camera', icon: 'camera', onPress: () => attach(true).catch((e) => ui.toast(message(e))) },
              ])
            }
          />
          <Glass style={styles.field}>
          <TextInput
            accessibilityLabel="Message"
            multiline
            value={text}
            onChangeText={setText}
            placeholder={question ? 'Or type your answer' : `Message ${bot?.name ?? ''}`}
            placeholderTextColor={theme.muted}
            selectionColor={tint(color)}
            keyboardAppearance="dark"
            style={styles.input}
          />
          </Glass>
          <IconButton
            icon={chat.replying ? 'stop' : 'send'}
            label={chat.replying ? 'Stop' : 'Send'}
            disabled={!chat.replying && (!canSend || !session)}
            color={chat.replying || canSend ? inkOn(color) : theme.secondary}
            background={chat.replying || canSend ? color : theme.card}
            onPress={() => (chat.replying ? chat.stop() : submit())}
          />
        </View>
        </View>
      </KeyboardAvoidingView>
      {headerInset > 0 && (
        // iOS does not fade an upside down list under its bar.
        <View pointerEvents="none" style={[styles.fade, { height: headerInset + 12 }]} />
      )}
      <Modal
        visible={!!preview}
        transparent
        animationType="fade"
        statusBarTranslucent
        navigationBarTranslucent
        onRequestClose={() => setPreview(null)}
      >
        <Pressable
          accessibilityRole="button"
          accessibilityLabel="Close image"
          style={{ flex: 1, backgroundColor: '#000000f2' }}
          onPress={() => setPreview(null)}
        >
          {preview && <Image source={{ uri: preview }} style={{ flex: 1 }} resizeMode="contain" />}
        </Pressable>
      </Modal>
    </View>
  );
}

function Choices({
  question, chosen, color, onChange, onAnswer,
}: {
  question: Question;
  chosen: string[];
  color: string;
  onChange: (chosen: string[]) => void;
  onAnswer: (answer: string) => void;
}) {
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
            color={color}
            icon={on ? 'check' : undefined}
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

const styles = StyleSheet.create({
  fade: {
    position: 'absolute', top: 0, left: 0, right: 0,
    backgroundImage: `linear-gradient(${theme.bg} 0%, ${theme.bg}e6 60%, ${theme.bg}00 100%)`,
  },
  composer: { flexDirection: 'row', alignItems: 'flex-end', gap: 8, paddingHorizontal: 10, paddingTop: 8 },
  // The height of the buttons beside it.
  field: { flex: 1, borderRadius: 24, ...(FLOATING_BARS ? {} : { backgroundColor: theme.card }) },
  input: {
    minHeight: BUTTON, maxHeight: 160, color: theme.text, fontSize: 16, lineHeight: 21,
    paddingHorizontal: 18, paddingVertical: (BUTTON - 22) / 2,
  },
  attachment: { width: 72, height: 72, borderRadius: 14 },
  remove: {
    position: 'absolute', right: 4, top: 4, width: 22, height: 22, borderRadius: 11,
    backgroundColor: '#000000b0', alignItems: 'center', justifyContent: 'center',
  },
  choices: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, paddingHorizontal: 14, paddingTop: 8 },
});
