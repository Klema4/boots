import { router, useFocusEffect } from 'expo-router';
import { useCallback } from 'react';
import { RefreshControl, ScrollView, View } from 'react-native';
import { useApi, useResource } from '../../lib/session';
import { theme } from '../../lib/theme';
import type { Connector } from '../../lib/types';
import { Monogram } from '../../ui/Avatar';
import { Button, Card, Fab, HAS_FAB, Header, IconButton, Loading, Notice, Row } from '../../ui/kit';

export function describe(c: Connector) {
  if (!c.enabled) return 'Turned off';
  if (c.last_error) return 'Needs attention';
  return [c.account_label, c.tools_count ? `${c.tools_count} tools` : null, c.allow_write ? 'can make changes' : 'read only']
    .filter(Boolean)
    .join(' · ');
}

export default function Connectors() {
  const api = useApi();
  const catalog = useResource('catalog', api.catalog);
  const connectors = useResource('connectors', () => api.connectors());
  // Changes made on the detail screen are not announced by the server.
  useFocusEffect(useCallback(() => void connectors.reload(), [connectors.reload]));
  const add = () => router.push('/connectors/add');
  const color = (c: Connector) =>
    (c.mcp_preset_id
      ? catalog.data?.mcp_presets.find((p) => p.id === c.mcp_preset_id)?.accent_hex
      : catalog.data?.providers.find((p) => p.id === c.provider)?.accent_hex) ?? theme.accent;
  const total = catalog.data ? catalog.data.providers.length + catalog.data.mcp_presets.length : 0;
  return (
    <View style={{ flex: 1 }}>
      <Header
        title="Connectors"
        back={false}
        right={!HAS_FAB && <IconButton icon="plus" label="Add a connector" onPress={add} />}
      />
      <ScrollView
        contentInsetAdjustmentBehavior="automatic"
        contentContainerStyle={{ padding: 16, paddingBottom: 96, gap: 12 }}
        refreshControl={
          <RefreshControl refreshing={connectors.refreshing} onRefresh={connectors.refresh} tintColor={theme.muted} />
        }
      >
        {connectors.data?.length ? (
          <Card>
            {connectors.data.map((c) => (
              <Row
                key={c.id}
                left={<Monogram name={c.label} color={c.last_error ? theme.red : color(c)} />}
                title={c.label}
                subtitle={describe(c)}
                onPress={() => router.push(`/connectors/${c.id}`)}
              />
            ))}
          </Card>
        ) : connectors.error ? <Notice error>{connectors.error}</Notice>
          : connectors.data ? (
            <Notice>Connect the apps you use, so your bots can look things up and get work done.</Notice>
          ) : <Loading />}
        <Button
          label={total ? `Browse ${total} connectors` : 'Browse connectors'}
          kind="plain"
          icon="search"
          onPress={add}
        />
      </ScrollView>
      <Fab icon="plus" label="Add" onPress={add} />
    </View>
  );
}
