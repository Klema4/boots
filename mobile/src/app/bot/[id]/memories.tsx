import { useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { RefreshControl } from 'react-native';
import { useApi, useResource } from '../../../lib/session';
import { theme } from '../../../lib/theme';
import { Button, Card, Empty, Failed, Field, IconButton, Loading, Row, Screen, useUi } from '../../../ui/kit';

export default function Memories() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const api = useApi();
  const ui = useUi();
  const memories = useResource(`memories:${id}`, () => api.memories(id), ['chat']);
  const [text, setText] = useState('');
  const [busy, setBusy] = useState(false);

  const add = async () => {
    setBusy(true);
    await ui.attempt(async () => {
      await api.addMemory(id, text.trim());
      setText('');
      await memories.reload();
    });
    setBusy(false);
  };
  return (
    <Screen
      title="Memories"
      refresh={<RefreshControl refreshing={memories.refreshing} onRefresh={memories.refresh} tintColor={theme.muted} />}
    >
      <Field
        value={text}
        onChangeText={setText}
        placeholder="Something the bot should always know"
        maxLength={500}
        multiline
        style={{ minHeight: 72 }}
      />
      <Button label="Remember" onPress={add} busy={busy} disabled={!text.trim()} />
      {memories.data?.length ? (
        <Card>
          {memories.data.map((memory) => (
            <Row
              key={memory.id}
              title={memory.category[0].toUpperCase() + memory.category.slice(1)}
              subtitle={memory.content}
              lines={8}
              right={
                <IconButton
                  icon="trash"
                  size={19}
                  color={theme.muted}
                  label="Forget"
                  onPress={() => ui.confirm(`Forget this?\n\n${memory.content}`, 'Forget', () =>
                    ui.attempt(async () => {
                      await api.deleteMemory(memory.id);
                      memories.update((list) => list.filter((m) => m.id !== memory.id));
                    }))}
                />
              }
            />
          ))}
        </Card>
      ) : memories.error ? <Failed from={memories} />
        : memories.data ? <Empty icon="brain" title="Nothing yet">The bot also saves facts from your chats.</Empty>
        : <Loading />}
    </Screen>
  );
}
