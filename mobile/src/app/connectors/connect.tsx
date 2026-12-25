import * as WebBrowser from 'expo-web-browser';
import { router, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { Linking, View } from 'react-native';
import type { NewConnector } from '../../lib/api';
import { CUSTOM, services, type Service } from '../../lib/connectors';
import { useApi, useResource } from '../../lib/session';
import { useTheme } from '../../lib/theme';
import type { Catalog } from '../../lib/types';
import { Abilities, ServiceHero } from '../../ui/ServiceHero';
import { Button, Card, Field, Heading, Loading, Notice, Screen, T, Toggle, useUi } from '../../ui/kit';

export default function ConnectService() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const api = useApi();
  const catalog = useResource('catalog', api.catalog);
  const service = services(catalog.data).find((s) => s.id === id);
  if (service) return <Connect service={service} google={catalog.data?.google_oauth} />;
  return (
    <Screen title="Add a connector">
      {catalog.error ? <Notice error>{catalog.error}</Notice>
        : catalog.data ? <Notice>This connector is not available.</Notice> : <Loading />}
    </Screen>
  );
}

function Connect({ service, google: googleSetup }: { service: Service; google: Catalog['google_oauth'] }) {
  const api = useApi();
  const ui = useUi();
  const theme = useTheme();
  const { name, app, preset: mcp } = service;
  const entry = (app ?? mcp)!;
  // Google sign-in needs an OAuth client that is set up once on the server. Other services
  // with a sign-in would need their own client, so the phone offers only their token.
  const google = !!app && /^(gmail|youtube|google_.+)$/.test(app.id);
  const googleMissing = google && !googleSetup?.configured;
  const signIn = mcp ? mcp.auth_mode === 'oauth' : google && !googleMissing;
  const usesToken = mcp ? /bearer/.test(mcp.auth_mode) : !!app?.auth_methods.includes('token');
  const needsToken = usesToken && (mcp ? mcp.auth_mode !== 'optional_bearer' : app?.requires_token !== false);

  const [token, setToken] = useState('');
  const [secret, setSecret] = useState('');
  const [url, setUrl] = useState(mcp?.url ?? app?.default_base_url ?? '');
  const [username, setUsername] = useState('');
  const [write, setWrite] = useState(false);
  const [busy, setBusy] = useState(false);
  const [waiting, setWaiting] = useState<{ manual: boolean } | null>(null);
  const [address, setAddress] = useState('');
  const showUrl = app ? app.requires_base_url || app.optional_base_url : mcp?.url_template;
  const missing =
    (needsToken && !token.trim()) ||
    (app?.requires_base_url && !url.trim()) ||
    (mcp?.url_template && (!url.trim() || /[{<]/.test(url))) ||
    (app?.requires_username && !username.trim()) ||
    (app?.requires_secondary_secret && !secret.trim());

  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    const ok = await ui.attempt(action);
    setBusy(false);
    return ok;
  };
  const done = () => {
    ui.toast(`${name} is connected.`);
    router.dismissTo('/connectors');
  };
  const connect = async () => {
    const body: NewConnector = mcp
      ? {
          provider: 'mcp', label: mcp.name, mcp_url: url.trim(), mcp_preset_id: mcp.id || undefined, allow_write: write,
          mcp_auth_header: mcp.auth_header ?? undefined, bearer_token: token.trim() || undefined,
        }
      : {
          provider: entry.id, allow_write: write, access_token: token.trim() || undefined,
          base_url: showUrl ? url.trim() || undefined : undefined,
          username: app?.requires_username ? username.trim() : undefined,
          secondary_secret: app?.requires_secondary_secret ? secret.trim() : undefined,
        };
    if (await run(() => api.addConnector(body))) done();
  };
  const startSignIn = () =>
    run(async () => {
      const before = new Set((await api.connectors()).map((c) => `${c.id}:${c.status}`));
      const { authorization_url, manual_callback } = await api.startSignIn(
        mcp ? 'mcp' : entry.id,
        mcp ? { mcp_url: url.trim(), mcp_preset_id: mcp.id, label: mcp.name, allow_write: write } : { allow_write: write },
      );
      if (!/^https?:\/\//i.test(authorization_url)) throw new Error('The service returned an invalid sign-in address.');
      setWaiting({ manual: !!manual_callback });
      await WebBrowser.openBrowserAsync(authorization_url, { showTitle: true, createTask: false });
      if (manual_callback) return;
      const added = (await api.connectors()).some(
        (c) => !before.has(`${c.id}:${c.status}`) && (mcp ? c.mcp_preset_id === mcp.id : c.provider === entry.id),
      );
      if (added) done();
    });
  const check = () =>
    run(async () => {
      const found = (await api.connectors()).some((c) => (mcp ? c.mcp_preset_id === mcp.id : c.provider === entry.id));
      if (!found) throw new Error('The sign-in is not finished yet.');
      done();
    });
  const finish = async () => {
    if (await run(() => api.completeSignIn(address.trim()))) done();
  };

  const docs = entry.docs_url;
  if (waiting) {
    return (
      <View style={{ flex: 1, backgroundColor: theme.bg }}>
        <Screen
          title={name}
          footer={
            waiting.manual
              ? <Button label="Finish" onPress={finish} busy={busy} disabled={!address.trim()} />
              : <Button label="I have signed in" onPress={check} busy={busy} />
          }
        >
          {waiting.manual ? (
            <>
              <T>After you allow access, the browser shows a page that cannot be opened. That is expected.</T>
              <T color={theme.secondary}>Copy the whole address from the browser and paste it here.</T>
              <Field
                label="Address from the browser"
                value={address}
                onChangeText={setAddress}
                autoCapitalize="none"
                autoCorrect={false}
                multiline
                placeholder="http://127.0.0.1:8080/v1/connectors/oauth/callback?code=…"
              />
            </>
          ) : (
            <T color={theme.secondary}>Finish signing in to {name} in the browser, then come back here.</T>
          )}
          <Button label="Open the sign-in again" kind="plain" onPress={startSignIn} disabled={busy} />
        </Screen>
      </View>
    );
  }
  return (
    <Screen
      title=""
      footer={
        <View style={{ gap: 8 }}>
          {signIn && (
            <Button label={`Sign in to ${name}`} onPress={startSignIn} busy={busy} disabled={!!(mcp?.url_template && missing)} />
          )}
          {!(mcp && signIn) && (
            <Button label="Connect" kind={signIn ? 'plain' : 'filled'} onPress={connect} busy={busy} disabled={!!missing} />
          )}
        </View>
      }
    >
      <ServiceHero id={service.id === CUSTOM ? 'mcp' : service.id} name={name} color={service.color}>
        <T size="small" color={theme.muted}>{service.mcp && service.id !== CUSTOM ? `${service.category} · MCP` : service.category}</T>
        <T color={theme.secondary} style={{ textAlign: 'center' }}>{service.description}</T>
      </ServiceHero>
      <Abilities read={app?.capabilities} write={app?.supports_write ? app.write_capabilities : []} allowed={write} />
      {(mcp || app?.supports_write) && (
        <Card>
          <Toggle label="Allow changes" hint="Bots can create, edit and send, not only read." value={write} onChange={setWrite} />
        </Card>
      )}
      {googleMissing && (
        <Notice>Signing in with Google has to be set up once in the desktop app. You can also paste an access token.</Notice>
      )}
      {(!!entry.setup_hint || showUrl || usesToken) && <Heading>How to connect</Heading>}
      {!!entry.setup_hint && <T size="small" color={theme.secondary} style={{ paddingHorizontal: 4 }}>{entry.setup_hint}</T>}
      {!!docs && /^https:\/\//.test(docs) && (
        <Button label={needsToken ? 'Where to get access' : 'Documentation'} kind="plain" icon="link" onPress={() => Linking.openURL(docs).catch(() => {})} />
      )}
      {showUrl && (
        <Field
          label={app?.base_url_label ?? 'Address'}
          placeholder={app?.base_url_placeholder ?? undefined}
          value={url}
          onChangeText={setUrl}
          autoCapitalize="none"
          autoCorrect={false}
          keyboardType="url"
        />
      )}
      {app?.requires_username && (
        <Field
          label={app.username_label ?? 'Username'}
          placeholder={app.username_placeholder ?? undefined}
          value={username}
          onChangeText={setUsername}
          autoCapitalize="none"
          autoCorrect={false}
        />
      )}
      {usesToken && (
        <Field
          label={`${entry.token_label || 'Token'}${needsToken ? '' : ' (optional)'}`}
          placeholder={entry.token_placeholder}
          value={token}
          onChangeText={setToken}
          secureTextEntry
          autoCapitalize="none"
          autoCorrect={false}
        />
      )}
      {app?.requires_secondary_secret && (
        <Field
          label={app.secondary_secret_label ?? 'Secret'}
          placeholder={app.secondary_secret_placeholder ?? undefined}
          value={secret}
          onChangeText={setSecret}
          secureTextEntry
          autoCapitalize="none"
          autoCorrect={false}
        />
      )}
    </Screen>
  );
}
