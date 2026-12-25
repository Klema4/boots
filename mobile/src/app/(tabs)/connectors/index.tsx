import { router, useFocusEffect } from 'expo-router';
import { useCallback } from 'react';
import { Pressable, ScrollView, StyleSheet, View } from 'react-native';
import { popular, serviceId, services, status } from '../../../lib/connectors';
import { useApi, useResource } from '../../../lib/session';
import { useTheme } from '../../../lib/theme';
import type { Connector } from '../../../lib/types';
import { Logo } from '../../../ui/Logo';
import { Button, Card, CardBody, Fab, HAS_FAB, Header, Heading, IconButton, Loading, Notice, Refresh, Row, T, useTabInset } from '../../../ui/kit';

function describe(c: Connector) {
  const { label, tone } = status(c);
  if (tone !== 'ok') return label;
  return [c.account_label, c.allow_write ? 'Can edit' : 'Read only'].filter(Boolean).join(' · ');
}

export default function Connectors() {
  const api = useApi();
  const theme = useTheme();
  const tabInset = useTabInset();
  const catalog = useResource('catalog', api.catalog);
  const connectors = useResource('connectors', () => api.connectors());
  // Changes made on the detail screen are not announced by the server.
  useFocusEffect(useCallback(() => void connectors.reload(), [connectors.reload]));
  const browse = () => router.push('/connectors/add');
  const all = services(catalog.data);
  const added = connectors.data;
  const connected = added?.filter((c) => status(c).tone === 'ok').length;
  const suggested = added ? popular(all, added, 8) : [];
  return (
    <View style={{ flex: 1, backgroundColor: theme.bg }}>
      <Header
        title="Connectors"
        subtitle={connected ? `${connected} connected` : undefined}
        back={false}
        right={!HAS_FAB && <IconButton icon="plus" label="Add a connector" onPress={browse} />}
      />
      <ScrollView
        contentInsetAdjustmentBehavior="automatic"
        contentContainerStyle={{ padding: 16, paddingTop: 4, paddingBottom: 16 + tabInset, gap: 12 }}
        refreshControl={<Refresh from={connectors} />}
      >
        {connectors.error && <Notice error>{connectors.error}</Notice>}
        {!added && !connectors.error && <Loading />}
        {added?.length === 0 && (
          <T color={theme.secondary} style={{ paddingHorizontal: 4 }}>
            Connect the apps you use, so your bots can look things up and get work done.
          </T>
        )}
        {!!added?.length && (
          <Card>
            {added.map((c) => {
              const id = serviceId(c);
              const { tone } = status(c);
              return (
                <Row
                  key={c.id}
                  left={<Logo id={id} name={c.label} color={all.find((s) => s.id === id)?.color} off={tone === 'off'} />}
                  title={c.label.replace(/ MCP$/, '')}
                  subtitle={describe(c)}
                  tone={tone === 'error' ? theme.red : undefined}
                  onPress={() => router.push(`/connectors/${c.id}`)}
                />
              );
            })}
          </Card>
        )}
        {suggested.length > 0 && (
          <>
            <Heading>Popular</Heading>
            <Card>
              <CardBody>
                <View style={styles.grid}>
                  {suggested.map((s) => (
                    <Pressable
                      key={s.id}
                      accessibilityRole="button"
                      accessibilityLabel={`Connect ${s.name}`}
                      onPress={() => router.push(`/connectors/connect?id=${s.id}`)}
                      style={({ pressed }) => [styles.tile, pressed && { opacity: 0.6 }]}
                    >
                      <Logo id={s.id} name={s.name} color={s.color} size={56} />
                      <T size="tiny" color={theme.secondary} numberOfLines={2} style={{ textAlign: 'center' }}>{s.name}</T>
                    </Pressable>
                  ))}
                </View>
              </CardBody>
            </Card>
          </>
        )}
        {!!added && (
          <Button label={all.length ? `Browse all ${all.length}` : 'Browse all'} kind="plain" icon="search" onPress={browse} />
        )}
      </ScrollView>
      <Fab icon="plus" label="Add" onPress={browse} />
    </View>
  );
}

const styles = StyleSheet.create({
  grid: { flexDirection: 'row', flexWrap: 'wrap', rowGap: 16 },
  tile: { width: '25%', alignItems: 'center', gap: 6, paddingHorizontal: 4 },
});
