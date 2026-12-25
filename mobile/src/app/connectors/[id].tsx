import { router, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { useApi, useResource } from '../../lib/session';
import { Button, Card, Loading, Notice, Row, Screen, Toggle, useUi } from '../../ui/kit';

export default function ConnectorDetail() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const api = useApi();
  const ui = useUi();
  const connectors = useResource('connectors', () => api.connectors());
  const [testing, setTesting] = useState(false);
  const c = connectors.data?.find((x) => x.id === id);
  if (!c) {
    return <Screen title="Connector">{connectors.data ? <Notice>This connector was removed.</Notice> : <Loading />}</Screen>;
  }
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
    <Screen title={c.label} subtitle={c.account_label ?? c.category}>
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
        {!!c.tools_count && <Row title="Tools" subtitle={String(c.tools_count)} />}
      </Card>
      {!!c.last_error && <Notice error>{c.last_error}</Notice>}
      <Button label="Test the connection" kind="plain" busy={testing} onPress={test} />
      <Button
        label="Remove connector"
        kind="danger"
        onPress={() => ui.confirm(`Remove ${c.label}? The saved access is deleted from the server.`, 'Remove', () =>
          ui.attempt(async () => {
            await api.deleteConnector(id);
            router.back();
          }))}
      />
    </Screen>
  );
}
