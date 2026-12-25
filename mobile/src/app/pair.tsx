import { Redirect, router, useLocalSearchParams } from 'expo-router';
import { useEffect, useState } from 'react';
import { View } from 'react-native';
import { pair } from '../lib/api';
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
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // The code can also be scanned while this screen is already open.
  useEffect(() => {
    if (!link.server || !link.code) return;
    setServer(link.server);
    setCode(link.code);
    setError(null);
  }, [link.server, link.code]);
  const url = serverUrl(server);

  // Pasting the whole link into either field works too.
  const paste = (text: string, set: (text: string) => void) => {
    const found = pairingLink(text);
    if (found) {
      setServer(found.server);
      setCode(found.code);
    } else {
      set(text);
    }
    setError(null);
  };
  const connect = async () => {
    if (!url || !code.trim()) return;
    setBusy(true);
    setError(null);
    try {
      await signIn(await pair(url, code));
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
      footer={<Button label="Connect" onPress={connect} busy={busy} disabled={!url || !code.trim()} />}
    >
      <View style={{ alignItems: 'center', flexDirection: 'row', justifyContent: 'center', gap: 12, marginVertical: 12 }}>
        <Avatar shape="cat" color="#2086ff" size={58} alive />
        <Avatar shape="hexagon" color="#ff9310" size={84} alive />
        <Avatar shape="ghost:happy" color="#a4dd2c" size={58} alive />
      </View>
      <T size="display" bold style={{ textAlign: 'center' }}>Connect to Boots</T>
      <T color={theme.secondary} style={{ textAlign: 'center', marginBottom: 8 }}>
        In the desktop app, open Settings, Account and choose Connect a phone. Scan the QR code with
        your camera, or type the details here.
      </T>
      <Field
        label="Server address"
        placeholder="192.168.1.20:8080"
        value={server}
        onChangeText={(text) => paste(text, setServer)}
        autoCapitalize="none"
        autoCorrect={false}
        keyboardType="url"
        returnKeyType="next"
      />
      <Field
        label="Device code"
        placeholder="Valid for 15 minutes"
        value={code}
        onChangeText={(text) => paste(text, setCode)}
        autoCapitalize="characters"
        autoCorrect={false}
        returnKeyType="go"
        onSubmitEditing={connect}
      />
      {plain && <Notice>This address is not encrypted. Use https:// outside your own network.</Notice>}
      {!!error && <Notice error>{error}</Notice>}
    </Screen>
  );
}
