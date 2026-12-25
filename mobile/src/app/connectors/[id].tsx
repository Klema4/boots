import { router, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { View } from 'react-native';
import { serviceId, services, status } from '../../lib/connectors';
import { useApi, useResource } from '../../lib/session';
import { useTheme } from '../../lib/theme';
import { DiscordChat } from '../../ui/DiscordChat';
import { Abilities, ServiceHero } from '../../ui/ServiceHero';
import { Button, Card, CardBody, Loading, Notice, Row, Screen, T, Toggle, useUi } from '../../ui/kit';

export default function ConnectorDetail() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const api = useApi();
  const ui = useUi();
  const theme = useTheme();
  const catalog = useResource('catalog', api.catalog);
  const connectors = useResource('connectors', () => api.connectors());
  const [testing, setTesting] = useState(false);
  const c = connectors.data?.find((x) => x.id === id);
  if (!c) {
    return (
      <Screen title="Connector">
        {connectors.error ? <Notice error>{connectors.error}</Notice>
          : connectors.data ? <Notice>This connector was removed.</Notice> : <Loading />}
      </Screen>
    );
  }
  const service = services(catalog.data).find((s) => s.id === serviceId(c));
  const name = c.label.replace(/ MCP$/, '');
  const { label, tone } = status(c);
  const change = (body: { enabled?: boolean; allow_write?: boolean }) =>
    ui.attempt(async () => {
      await api.updateConnector(id, body);
      await connectors.reload();
    });
  const test = async () => {
    setTesting(true);
    if (await ui.attempt(() => api.testConnector(id))) ui.toast('The connection works.');
    await connectors.reload();
    setTesting(false);
  };
  return (
    <Screen title="">
      <ServiceHero id={serviceId(c)} name={name} color={service?.color} off={tone === 'off'}>
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: { ok: theme.green, off: theme.muted, error: theme.red }[tone] }} />
          <T size="small" color={theme.secondary} style={{ flexShrink: 1 }}>
            {[label, c.account_label].filter(Boolean).join(' · ')}
          </T>
        </View>
      </ServiceHero>
      {!!c.last_error && (
        <Card><CardBody><T size="small" color={theme.red} selectable>{c.last_error}</T></CardBody></Card>
      )}
      <Card>
        <Toggle label="Available to bots" value={c.enabled} onChange={(enabled) => change({ enabled })} />
        {c.supports_write && (
          <Toggle
            label="Allow changes"
            hint="Bots can create, edit and send, not only read."
            value={c.allow_write}
            onChange={(allow_write) => change({ allow_write })}
          />
        )}
        {!!c.tools_count && <Row title="Tools" right={<T color={theme.secondary}>{String(c.tools_count)}</T>} />}
      </Card>
      {c.provider === 'discord' && <DiscordChat />}
      <Abilities
        read={service?.app?.capabilities}
        write={c.supports_write ? service?.app?.write_capabilities : []}
        allowed={c.allow_write}
      />
      <Button label="Test the connection" kind="plain" busy={testing} onPress={test} />
      <Button
        label="Remove connector"
        kind="danger"
        onPress={() => ui.confirm(`Remove ${name}? The saved access is deleted from the server.`, 'Remove', () =>
          ui.attempt(async () => {
            await api.deleteConnector(id);
            router.back();
          }))}
      />
    </Screen>
  );
}
