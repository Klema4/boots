import { router } from 'expo-router';
import { useCallback, useMemo, useRef, useState } from 'react';
import { FlatList, ScrollView, View } from 'react-native';
import { search, serviceId, services, type Service } from '../../lib/connectors';
import { useApi, useResource } from '../../lib/session';
import { useTheme } from '../../lib/theme';
import { Icon } from '../../ui/icons';
import { Logo } from '../../ui/Logo';
import { CardRow, Chip, Empty, Failed, Header, Loading, Row, SearchField, useHeaderInset } from '../../ui/kit';
import { useSideInsets } from '../../ui/native';

export default function AddConnector() {
  const api = useApi();
  const theme = useTheme();
  const headerInset = useHeaderInset();
  const catalog = useResource('catalog', api.catalog);
  const connectors = useResource('connectors', () => api.connectors());
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState<string | null>(null);
  const list = useRef<FlatList<Service>>(null);
  const { right } = useSideInsets();

  const all = services(catalog.data);
  const categories = useMemo(() => {
    const count = new Map<string, number>();
    for (const s of all) count.set(s.category, (count.get(s.category) ?? 0) + 1);
    return [...count].sort((a, b) => b[1] - a[1]).map(([name]) => name);
  }, [all]);
  const shown = useMemo(() => search(all, query, category), [all, query, category]);
  const added = useMemo(() => new Map(connectors.data?.map((c) => [serviceId(c), c.id])), [connectors.data]);

  const toTop = () => list.current?.scrollToOffset({ offset: 0, animated: false });
  const open = useCallback((s: Service) => {
    const existing = added.get(s.id);
    router.push(existing && !s.app?.allow_multiple ? `/connectors/${existing}` : `/connectors/connect?id=${s.id}`);
  }, [added]);

  return (
    <View style={{ flex: 1, backgroundColor: theme.bg }}>
      <Header title="Add a connector" />
      <View style={{ paddingTop: headerInset, paddingBottom: 12, gap: 12 }}>
        <View style={{ paddingHorizontal: 16 }}>
          <SearchField
            label={all.length ? `Search ${all.length} connectors` : 'Search connectors'}
            value={query}
            onChangeText={(text) => {
              setQuery(text);
              toTop();
            }}
          />
        </View>
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          keyboardShouldPersistTaps="handled"
          // Room for the glass, which grows when touched.
          style={{ flexGrow: 0, marginVertical: -8, marginRight: Math.min(16, right) }}
          contentContainerStyle={{ gap: 8, paddingHorizontal: 16, paddingVertical: 8 }}
        >
          {all.length > 0 && [null, ...categories].map((name) => (
            <Chip
              key={name ?? ''}
              label={name ?? 'All'}
              selected={category === name}
              onPress={() => {
                setCategory(category === name ? null : name);
                toTop();
              }}
            />
          ))}
        </ScrollView>
      </View>
      <FlatList
        ref={list}
        data={shown}
        keyExtractor={(s) => s.id}
        keyboardShouldPersistTaps="handled"
        keyboardDismissMode="on-drag"
        initialNumToRender={12}
        windowSize={7}
        contentContainerStyle={{ flexGrow: 1, paddingBottom: 40 }}
        ListEmptyComponent={
          catalog.error ? <Failed from={catalog} />
            : catalog.data ? <Empty icon="search" title="Nothing found">Try another word or category.</Empty>
            : <Loading />
        }
        renderItem={({ item: s, index }) => (
          <CardRow first={index === 0} last={index === shown.length - 1}>
            <Row
              left={<Logo id={s.id === 'custom' ? 'mcp' : s.id} name={s.name} color={s.color} />}
              title={s.name}
              tag={s.mcp && s.id !== 'custom' ? 'MCP' : undefined}
              subtitle={s.description}
              lines={2}
              right={added.has(s.id) ? <Icon name="check" size={20} color={theme.green} /> : undefined}
              onPress={() => open(s)}
            />
          </CardRow>
        )}
      />
    </View>
  );
}
