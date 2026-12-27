import { Redirect, router, useLocalSearchParams } from 'expo-router';
import { useEffect, useState } from 'react';
import { View } from 'react-native';
import { pair, register } from '../lib/api';
import { pairingLink, serverUrl } from '../lib/protocol';
import { message, useSession } from '../lib/session';
import { useTheme } from '../lib/theme';
import { Avatar } from '../ui/Avatar';
import { Button, Field, Notice, Screen, T } from '../ui/kit';

export default function Pair() {
  // Filled in when the phone's camera opens the QR code from the desktop app.
  const link = useLocalSearchParams<{ server?: string; code?: string }>();
  const { api, signIn } = useSession();
  const theme = useTheme();
  const [server, setServer] = useState(link.server ?? '');
  const [code, setCode] = useState(link.code ?? '');
  const [creating, setCreating] = useState(false);
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // The code can also be scanned while this screen is already open.
  useEffect(() => {
    if (!link.server || !link.code) return;
    setCreating(false);
    setPassword('');
    setServer(link.server);
    setCode(link.code);
    setError(null);
  }, [link.server, link.code]);
  const url = serverUrl(server);

  // Pasting the whole link into either field works too.
  const paste = (text: string, set: (text: string) => void) => {
    const found = pairingLink(text);
    if (found) {
      setCreating(false);
      setPassword('');
      setServer(found.server);
      setCode(found.code);
    } else {
      set(text);
    }
    setError(null);
  };
  const connect = async () => {
    if (busy || !url || (!creating && !code.trim())) return;
    setBusy(true);
    setError(null);
    try {
      const credentials = creating ? await register(url, password) : await pair(url, code);
      await signIn(credentials);
      router.replace('/');
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  const plain = url?.startsWith('http://') && !/^http:\/\/(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|100\.|\[)/.test(url) && !/\.local(:|$)/.test(url) && url.includes('.');

  // Android repeats the last link when it restarts the app.
  if (api && link.code && link.code === api.credentials.code) return <Redirect href="/" />;
  return (
    <Screen
      title={api ? 'Connect again' : ''}
      back={!!api}
      footer={<Button label={creating ? 'Register' : 'Connect'} onPress={connect} busy={busy} disabled={!url || (!creating && !code.trim())} />}
    >
      <View style={{ alignItems: 'center', flexDirection: 'row', justifyContent: 'center', gap: 12, marginVertical: 12 }}>
        <Avatar shape="cat" color="#2086ff" size={58} alive />
        <Avatar shape="hexagon" color="#ff9310" size={84} alive />
        <Avatar shape="ghost:happy" color="#a4dd2c" size={58} alive />
      </View>
      <T size="display" bold style={{ textAlign: 'center' }}>{creating ? 'Create an account' : 'Connect to Boots'}</T>
      <T color={theme.secondary} style={{ textAlign: 'center', marginBottom: 8 }}>
        {creating
          ? 'Join a public server with your own private bot. Leave the password blank if none is required.'
          : 'An invitation creates your own account. To connect an existing one, use a device code or scan the QR code from Settings → Account → Connect a phone.'}
      </T>
      <Field
        label="Server address"
        placeholder="192.168.1.20:8080"
        value={server}
        editable={!busy}
        onChangeText={(text) => paste(text, setServer)}
        autoCapitalize="none"
        autoCorrect={false}
        keyboardType="url"
        returnKeyType="next"
      />
      {creating ? (
        <Field
          key="password"
          label="Server password (if required)"
          secureTextEntry
          value={password}
          editable={!busy}
          onChangeText={(text) => { setPassword(text); setError(null); }}
          autoCapitalize="none"
          autoCorrect={false}
          returnKeyType="go"
          onSubmitEditing={connect}
        />
      ) : (
        <Field
          key="code"
          label="Invitation or device code"
          placeholder="One-time code"
          value={code}
          editable={!busy}
          onChangeText={(text) => paste(text, setCode)}
          autoCapitalize="characters"
          autoCorrect={false}
          returnKeyType="go"
          onSubmitEditing={connect}
        />
      )}
      <Button
        kind="plain"
        label={creating ? 'Use an invitation or device code' : 'Create a new account'}
        disabled={busy}
        onPress={() => {
          setCreating(!creating);
          setCode('');
          setPassword('');
          setError(null);
        }}
      />
      {plain && <Notice>This address is not encrypted. Use https:// outside your own network.</Notice>}
      {!!error && <Notice error>{error}</Notice>}
    </Screen>
  );
}
