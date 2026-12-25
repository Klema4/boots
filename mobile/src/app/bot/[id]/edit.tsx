import { router, useLocalSearchParams } from 'expo-router';
import { useEffect, useState } from 'react';
import { Pressable, StyleSheet, View } from 'react-native';
import { serviceId } from '../../../lib/connectors';
import { useApi, useResource } from '../../../lib/session';
import { botColor, inkOn, theme, tones } from '../../../lib/theme';
import type { Bot } from '../../../lib/types';
import { Avatar, COLORS, FACES, SHAPES, parseShape, shapeSlug, type Face } from '../../../ui/Avatar';
import { Cookie } from '../../../ui/Cookie';
import { Icon } from '../../../ui/icons';
import { Logo } from '../../../ui/Logo';
import { FLOATING_BARS } from '../../../ui/native';
import { Button, Card, CardBody, Field, IconButton, Loading, Row, Screen, Segments, T, Toggle, useUi } from '../../../ui/kit';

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
          color={tones(draft.color).mine}
          busy={busy}
          disabled={!draft.name.trim()}
          onPress={save}
        />
      }
    >
      <Look draft={draft} onChange={set} />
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
                    left={<Logo id={serviceId(c)} name={c.label} size={36} off={!c.enabled} />}
                    label={c.label}
                    hint={c.account_label ?? undefined}
                    color={tones(draft.color).mine}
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
                    color={tones(draft.color).mine}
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

/** The bot on a stage of its color, and everything it can look like. */
function Look({ draft, onChange }: { draft: Draft; onChange: (change: Partial<Draft>) => void }) {
  const [tab, setTab] = useState(0);
  const t = tones(draft.color);
  const bot = <Avatar shape={shapeSlug(draft.shape, draft.face)} color={draft.color} size={118} alive />;
  const behind = FLOATING_BARS ? t.deep : t.top;
  const face = (shape: string, face: Face) => <Avatar shape={shapeSlug(shape, face)} color={draft.color} size={37} />;
  return (
    <>
      {FLOATING_BARS ? (
        <View style={{ alignItems: 'center', paddingVertical: 8 }}>{bot}</View>
      ) : (
        <View style={[styles.stage, { backgroundColor: t.top }]}><Cookie color={t.deep} size={196}>{bot}</Cookie></View>
      )}
      <Card>
        <CardBody>
          <Segments options={['Shape', 'Face', 'Color']} selected={tab} onSelect={setTab} tones={t} />
          <View accessibilityRole="radiogroup" style={styles.grid}>
            {tab === 0 && SHAPES.map((shape) => (
              <Choice key={shape} label={shape.replace('_', ' ')} color={behind} selected={shape === draft.shape} onPress={() => onChange({ shape })}>
                {face(shape, draft.face)}
              </Choice>
            ))}
            {tab === 1 && FACES.map((option) => (
              <Choice key={option} label={option} color={behind} selected={option === draft.face} onPress={() => onChange({ face: option })}>
                {face(draft.shape, option)}
              </Choice>
            ))}
            {tab === 2 && COLORS.map(({ name, hex }) => {
              const selected = hex === draft.color.toLowerCase();
              return (
                <Choice key={hex} label={name} selected={selected} onPress={() => onChange({ color: hex })}>
                  <View style={[styles.swatch, { backgroundColor: hex }, selected && !FLOATING_BARS && { borderRadius: 12 }]}>
                    {selected && <Icon name="check" size={22} color={inkOn(hex)} />}
                  </View>
                </Choice>
              );
            })}
          </View>
        </CardBody>
      </Card>
    </>
  );
}

function Choice({
  label, selected, color, onPress, children,
}: {
  label: string;
  selected: boolean;
  /** Behind the selected one. */
  color?: string;
  onPress: () => void;
  children: React.ReactNode;
}) {
  return (
    <Pressable
      accessibilityRole="radio"
      accessibilityLabel={label}
      accessibilityState={{ selected }}
      onPress={onPress}
      style={[styles.choice, selected && { backgroundColor: color }]}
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
  stage: { borderRadius: 32, alignItems: 'center', paddingVertical: 20 },
  grid: { flexDirection: 'row', flexWrap: 'wrap' },
  // Seven in a row. A full seventh would not fit after rounding.
  choice: { width: '14.28%', height: 50, borderRadius: 16, alignItems: 'center', justifyContent: 'center' },
  swatch: { width: 38, height: 38, borderRadius: 19, alignItems: 'center', justifyContent: 'center' },
});
