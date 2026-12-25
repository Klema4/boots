import Constants from 'expo-constants';
import { useEffect, useState } from 'react';
import { Pressable, View } from 'react-native';
import { useApi, useResource, useSession } from '../../../lib/session';
import { theme } from '../../../lib/theme';
import { Button, Card, Field, Row, Screen, T, useUi } from '../../../ui/kit';

const AVATARS = ['👤', '🐱', '🐶', '🦊', '🐼', '🐸', '🐙', '🐝'];

export default function Settings() {
  const api = useApi();
  const ui = useUi();
  const { signOut } = useSession();
  const members = useResource('members', api.members, ['members']);
  const instructions = useResource('instructions', api.instructions);
  const me = members.data?.find((m) => m.me);
  const [name, setName] = useState<string | null>(null);
  const [avatar, setAvatar] = useState<string | null>(null);
  const [text, setText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!me) return;
    setName((current) => current ?? me.name);
    setAvatar((current) => current ?? me.avatar);
  }, [me]);
  useEffect(() => {
    if (instructions.data !== undefined) setText((current) => current ?? instructions.data!);
  }, [instructions.data]);

  const profileChanged = !!me && name !== null && (name.trim() !== me.name || avatar !== me.avatar);
  const textChanged = text !== null && instructions.data !== undefined && text !== instructions.data;
  const save = async () => {
    setBusy(true);
    const saved = await ui.attempt(async () => {
      if (profileChanged) await api.saveProfile(name!.trim(), avatar || AVATARS[0]);
      if (textChanged) await api.saveInstructions(text!);
      await Promise.all([members.reload(), instructions.reload()]);
    });
    setBusy(false);
    if (saved) ui.toast('Saved');
  };

  return (
    <Screen title="Settings" back={false}>
      <Field label="Your name" value={name ?? ''} onChangeText={setName} maxLength={40} />
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
        {AVATARS.map((emoji) => (
          <Pressable
            key={emoji}
            accessibilityRole="radio"
            accessibilityState={{ selected: emoji === avatar }}
            onPress={() => setAvatar(emoji)}
            style={{
              width: 52, height: 52, borderRadius: emoji === avatar ? 18 : 26, alignItems: 'center', justifyContent: 'center',
              backgroundColor: emoji === avatar ? theme.accent : theme.recessed,
            }}
          >
            <T style={{ fontSize: 21, lineHeight: 28 }}>{emoji}</T>
          </Pressable>
        ))}
      </View>
      <Field
        label="Instructions for all bots"
        hint="Only you and your bots see this."
        multiline
        value={text ?? ''}
        onChangeText={setText}
        placeholder="For example: Answer in Czech and be brief."
      />
      <Button label="Save" onPress={save} busy={busy} disabled={!profileChanged && !textChanged} />
      <Card style={{ marginTop: 12 }}>
        <Row title="Server" subtitle={api.credentials.server} lines={2} />
        <Row title="App version" subtitle={Constants.expoConfig?.version ?? ''} />
      </Card>
      <Button
        label="Disconnect this phone"
        kind="danger"
        onPress={() => ui.confirm(
          'Disconnect this phone? Your bots and chats stay on the server. You will need a new code to connect again.',
          'Disconnect',
          () => ui.attempt(signOut),
        )}
      />
    </Screen>
  );
}
