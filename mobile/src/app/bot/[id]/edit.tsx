import { router, useLocalSearchParams } from 'expo-router';
import { useEffect, useRef, useState, type ComponentRef } from 'react';
import { Pressable, ScrollView, StyleSheet, View } from 'react-native';
import { useApi, useResource } from '../../../lib/session';
import { botColor, theme } from '../../../lib/theme';
import type { Bot } from '../../../lib/types';
import { Avatar, COLORS, FACES, SHAPES, parseShape, shapeSlug, type Face } from '../../../ui/Avatar';
import { Button, Card, Field, IconButton, Loading, Row, Screen, T, Toggle, useUi } from '../../../ui/kit';

type Draft = { name: string; instructions: string; model: string; color: string; shape: string; face: Face };

function draftOf(bot: Bot | undefined, index: number): Draft {
  if (bot) {
    return {
      name: bot.name, instructions: bot.instructions, model: bot.chat_model ?? '',
      color: botColor(bot, index), ...parseShape(bot.avatar_shape, bot.id, index),
    };
  }
  const pick = <V,>(list: readonly V[]) => list[Math.floor(Math.random() * list.length)];
  return {
    name: '', instructions: '', model: '', color: pick(COLORS).hex, shape: pick(SHAPES), face: 'classic',
  };
}

export default function EditBot() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const isNew = id === 'new';
  const api = useApi();
  const ui = useUi();
  const bots = useResource('bots', api.bots);
  const members = useResource('members', api.members, ['members', 'bots']);
  const connectors = useResource(`connectors:${id}`, () => (isNew ? Promise.resolve([]) : api.connectors(id)));
  const index = bots.data?.findIndex((b) => b.id === id) ?? -1;
  const bot = bots.data?.[index];
  const [draft, setDraft] = useState<Draft | null>(() => (isNew || bot ? draftOf(bot, index) : null));
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (bot) setDraft((current) => current ?? draftOf(bot, index));
  }, [bot, index]);
  if (!draft) return <Screen title="Bot"><Loading /></Screen>;
  const set = (change: Partial<Draft>) => setDraft({ ...draft, ...change });
  const slug = shapeSlug(draft.shape, draft.face);

  const save = async () => {
    setBusy(true);
    const body = {
      name: draft.name.trim(), accent_color: draft.color, avatar_shape: slug, chat_model: draft.model.trim(),
      ...(draft.instructions.trim() ? { instructions: draft.instructions.trim() } : {}),
    };
    const done = await ui.attempt(async () => {
      if (isNew) {
        const created = await api.createBot(body);
        router.replace(`/bot/${created.id}`);
      } else {
        await api.updateBot(id, body);
        router.back();
      }
    });
    if (!done) setBusy(false);
  };
  const others = members.data?.filter((m) => !m.me) ?? [];

  return (
    <Screen
      title={isNew ? 'New bot' : 'Edit bot'}
      footer={
        <Button
          label={isNew ? 'Create bot' : 'Save'}
          color={draft.color}
          busy={busy}
          disabled={!draft.name.trim()}
          onPress={save}
        />
      }
    >
      <View style={{ alignItems: 'center', paddingVertical: 14 }}>
        <Avatar shape={slug} color={draft.color} size={128} alive />
      </View>
      <Picker label="Shape" selected={SHAPES.indexOf(draft.shape)}>
        {SHAPES.map((shape) => (
          <Choice key={shape} label={shape.replace('_', ' ')} selected={shape === draft.shape} onPress={() => set({ shape })}>
            <Avatar shape={shapeSlug(shape, draft.face)} color={draft.color} size={44} />
          </Choice>
        ))}
      </Picker>
      <Picker label="Face" selected={FACES.indexOf(draft.face)}>
        {FACES.map((face) => (
          <Choice key={face} label={face} selected={face === draft.face} onPress={() => set({ face })}>
            <Avatar shape={shapeSlug(draft.shape, face)} color={draft.color} size={44} />
          </Choice>
        ))}
      </Picker>
      <Picker label="Color" selected={COLORS.findIndex((c) => c.hex === draft.color.toLowerCase())}>
        {COLORS.map(({ name, hex }) => (
          <Choice key={hex} label={name} selected={hex === draft.color.toLowerCase()} onPress={() => set({ color: hex })}>
            <View style={{ width: 34, height: 34, borderRadius: 17, backgroundColor: hex }} />
          </Choice>
        ))}
      </Picker>
      <Field label="Name" value={draft.name} onChangeText={(name) => set({ name })} maxLength={128} placeholder="Petra" />
      <Field
        label="Instructions"
        multiline
        value={draft.instructions}
        onChangeText={(instructions) => set({ instructions })}
        placeholder="What is the bot for, and how should it behave?"
      />
      <ModelField value={draft.model} onChange={(model) => set({ model })} />
      {!isNew && bot?.owned && (
        <>
          <Card>
            <Row title="Memories" subtitle="What the bot remembers about you" onPress={() => router.push(`/bot/${id}/memories`)} />
            {!bot.shared && (
              <Row title="Computer" subtitle="Files, terminal and desktop" onPress={() => router.push(`/bot/${id}/computer`)} />
            )}
          </Card>
          {!!connectors.data?.length && (
            <>
              <T size="small" color={theme.secondary}>Connectors this bot may use</T>
              <Card>
                {connectors.data.map((c) => (
                  <Toggle
                    key={c.id}
                    label={c.label}
                    hint={c.account_label ?? undefined}
                    color={draft.color}
                    value={c.enabled && c.enabled_for_bot !== false}
                    disabled={!c.enabled}
                    onChange={(enabled) => ui.attempt(async () => {
                      await api.setBotConnector(id, c.id, enabled);
                      connectors.update((list) => list.map((x) => (x.id === c.id ? { ...x, enabled_for_bot: enabled } : x)));
                    })}
                  />
                ))}
              </Card>
            </>
          )}
          {others.length > 0 && (
            <>
              <T size="small" color={theme.secondary}>Share with</T>
              <Card>
                {others.map((m) => (
                  <Toggle
                    key={m.id}
                    label={`${m.avatar}  ${m.name}`}
                    color={draft.color}
                    value={m.shares.includes(id)}
                    onChange={(on) => ui.attempt(async () => {
                      await api.setAccess(id, m.id, on);
                      members.reload();
                    })}
                  />
                ))}
              </Card>
            </>
          )}
          <Button
            label="Archive bot"
            kind="danger"
            onPress={() => ui.confirm(`Archive ${bot.name}? It disappears from the list along with its chats.`, 'Archive bot', () =>
              ui.attempt(async () => {
                await api.archiveBot(id);
                router.dismissAll();
              }))}
          />
        </>
      )}
    </Screen>
  );
}

function Picker({ label, selected, children }: { label: string; selected: number; children: React.ReactNode }) {
  const list = useRef<ComponentRef<typeof ScrollView>>(null);
  const start = useRef(selected);
  return (
    <View style={{ gap: 6 }}>
      <T size="small" color={theme.secondary}>{label}</T>
      <ScrollView
        ref={list}
        // Shows the current choice, with two others before it. Choices are 60 wide.
        onLayout={() => list.current?.scrollTo({ x: Math.max(0, (start.current - 2) * 60), animated: false })}
        horizontal
        showsHorizontalScrollIndicator={false}
        style={{ marginHorizontal: -16 }}
        contentContainerStyle={{ paddingHorizontal: 12, gap: 4 }}
      >
        {children}
      </ScrollView>
    </View>
  );
}

function Choice({
  label, selected, onPress, children,
}: {
  label: string;
  selected: boolean;
  onPress: () => void;
  children: React.ReactNode;
}) {
  return (
    <Pressable
      accessibilityRole="radio"
      accessibilityLabel={label}
      accessibilityState={{ selected }}
      onPress={onPress}
      style={[styles.choice, selected && { borderColor: theme.text }]}
    >
      {children}
    </Pressable>
  );
}

function ModelField({ value, onChange }: { value: string; onChange: (value: string) => void }) {
  const api = useApi();
  const models = useResource('models', api.models);
  const [focused, setFocused] = useState(false);
  const words = value.toLowerCase().split(/\s+/).filter(Boolean);
  const found = focused
    ? (models.data ?? []).filter((m) => m !== value && words.every((w) => m.toLowerCase().includes(w))).slice(0, 6)
    : [];
  return (
    <View style={{ gap: 6 }}>
      <View>
        <Field
          label="Model"
          value={value}
          onChangeText={onChange}
          onFocus={() => setFocused(true)}
          // Leave the suggestions up long enough to be tapped.
          onBlur={() => setTimeout(() => setFocused(false), 200)}
          autoCapitalize="none"
          autoCorrect={false}
          placeholder="Server default"
          style={{ paddingRight: 48 }}
        />
        {!!value && (
          <View style={{ position: 'absolute', right: 2, bottom: 2 }}>
            <IconButton icon="close" size={17} color={theme.muted} label="Use the server default" onPress={() => onChange('')} />
          </View>
        )}
      </View>
      {found.length > 0 && (
        <Card>
          {found.map((model) => (
            <Row
              key={model}
              title={model}
              right={null}
              onPress={() => {
                onChange(model);
                setFocused(false);
              }}
            />
          ))}
        </Card>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  choice: {
    width: 56, height: 56, borderRadius: 28, borderWidth: 2, borderColor: 'transparent',
    alignItems: 'center', justifyContent: 'center',
  },
});
