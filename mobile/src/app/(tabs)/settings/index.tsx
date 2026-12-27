import * as Clipboard from 'expo-clipboard';
import Constants from 'expo-constants';
import { router } from 'expo-router';
import { useEffect, useState } from 'react';
import { View, useWindowDimensions } from 'react-native';
import { useApi, useResource, useSession } from '../../../lib/session';
import { useTheme } from '../../../lib/theme';
import { Icon } from '../../../ui/icons';
import { Pick, Swatch } from '../../../ui/motion';
import { FLOATING_BARS } from '../../../ui/native';
import { Button, Card, Field, Heading, Row, Screen, T, Toggle, useUi } from '../../../ui/kit';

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
  const registration = me?.registration;
  const [changingAccess, setChangingAccess] = useState(false);
  const [copying, setCopying] = useState(false);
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

  const changeRegistration = (enabled: boolean) => {
    if (!me?.admin || !registration || changingAccess) return;
    const change = async () => {
      setChangingAccess(true);
      await ui.attempt(() => api.setRegistration(enabled));
      await members.reload();
      setChangingAccess(false);
    };
    if (!enabled) return change();
    const required = registration.password_required ? 'password' : 'address';
    ui.confirm(
      `Anyone with the server ${required} can join, use server credits and see bots shared with everyone.`,
      'Allow registration',
      change,
    );
  };
  const copyCode = async (device: boolean) => {
    if (copying) return;
    setCopying(true);
    await ui.attempt(async () => {
      const { code } = await api.invite(device);
      await Clipboard.setStringAsync(code);
      ui.toast(device ? 'Device code copied · Valid for 15 minutes' : 'Invitation copied · Valid for 24 hours');
    });
    setCopying(false);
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
        <Row
          left={<Swatch color={theme.recessed} selected size={44}><Icon name="gear" size={23} color={theme.text} /></Swatch>}
          title="Models"
          subtitle="Personal OpenRouter keys and connected computers"
          lines={2}
          onPress={() => router.push('/models')}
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
      {me?.admin && (
        <>
          <Heading>Server access</Heading>
          <Card>
            {members.error ? (
              <Row title="Retry" subtitle="Couldn’t check registration." onPress={members.reload} />
            ) : registration ? (
              <Toggle
                label="Public registration"
                hint={!registration.public
                  ? 'Private · New members need an invitation.'
                  : registration.password_required
                    ? 'Public · Anyone with the server password can join.'
                    : 'Public · Anyone with the server address can join.'}
                value={registration.public}
                disabled={changingAccess}
                onChange={changeRegistration}
              />
            ) : (
              <Row title="Public registration" subtitle="Update Boots server to change registration here." lines={3} />
            )}
            <Row
              title="Copy invitation"
              subtitle="Send the server address and invitation privately. The recipient has 24 hours to create a separate account with a private bot."
              lines={6}
              right={<Icon name="copy" color={theme.accent} size={20} />}
              onPress={copying ? undefined : () => copyCode(false)}
            />
          </Card>
        </>
      )}
      <Heading>Your devices</Heading>
      <Card>
        <Row
          title="Copy my device code"
          subtitle="This gives full access to your account. Keep it private. It expires in 15 minutes."
          lines={5}
          right={<Icon name="copy" color={theme.accent} size={20} />}
          onPress={copying ? undefined : () => copyCode(true)}
        />
      </Card>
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
