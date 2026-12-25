import Constants from 'expo-constants';
import { router } from 'expo-router';
import { useEffect, useState } from 'react';
import { View, useWindowDimensions } from 'react-native';
import { useApi, useResource, useSession } from '../../../lib/session';
import { useTheme } from '../../../lib/theme';
import { Icon } from '../../../ui/icons';
import { Pick, Swatch } from '../../../ui/motion';
import { FLOATING_BARS } from '../../../ui/native';
import { Button, Card, Field, Row, Screen, T, useUi } from '../../../ui/kit';

const AVATARS = ['👤', '🐱', '🐶', '🦊', '🐼', '🐸', '🐙', '🐝'];

export default function Settings() {
  const api = useApi();
  const ui = useUi();
  const theme = useTheme();
  const { signOut } = useSession();
  const wide = useWindowDimensions().width > 700 && FLOATING_BARS;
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
    <Screen title="Settings" subtitle={me?.name} back={false} tab>
      <Card>
        <Row
          left={<Swatch color={theme.accent} selected size={44}><Icon name="palette" size={24} color={theme.onAccent} /></Swatch>}
          title="Appearance"
          subtitle="Colors, text size and motion"
          lines={2}
          onPress={() => router.push('/appearance')}
        />
      </Card>
      <Field label="Your name" value={name ?? ''} onChangeText={setName} maxLength={40} />
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', rowGap: 10 }}>
        {AVATARS.map((emoji) => (
          <Pick key={emoji} label={emoji} selected={emoji === avatar} size={52} onPress={() => setAvatar(emoji)} style={{ width: wide ? '12.5%' : '25%' }}>
            <Swatch color={emoji === avatar ? theme.accent : theme.recessed} selected={emoji === avatar} size={52}>
              <T size="title">{emoji}</T>
            </Swatch>
          </Pick>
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
