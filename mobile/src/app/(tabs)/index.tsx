import { router } from 'expo-router';
import { FlatList, Pressable, RefreshControl, StyleSheet, View } from 'react-native';
import { useApi, useResource } from '../../lib/session';
import { botColor, theme } from '../../lib/theme';
import type { Bot } from '../../lib/types';
import { Avatar } from '../../ui/Avatar';
import { Button, Fab, HAS_FAB, Header, IconButton, Loading, Notice, T, useUi } from '../../ui/kit';

export default function Bots() {
  const api = useApi();
  const ui = useUi();
  const bots = useResource('bots', api.bots, ['bots', 'chat', 'members']);

  const add = () => router.push('/bot/new/edit');
  const more = (bot: Bot) => {
    if (!bot.owned) return;
    ui.sheet(bot.name, [
      { label: 'Edit', icon: 'gear', onPress: () => router.push(`/bot/${bot.id}/edit`) },
      { label: 'Memories', icon: 'brain', onPress: () => router.push(`/bot/${bot.id}/memories`) },
      ...(bot.shared ? [] : [
        { label: 'Computer', icon: 'computer' as const, onPress: () => router.push(`/bot/${bot.id}/computer`) },
      ]),
    ]);
  };

  return (
    <View style={{ flex: 1 }}>
      <Header
        title="Boots"
        back={false}
        right={!HAS_FAB && <IconButton icon="plus" label="New bot" onPress={add} />}
      />
      <FlatList
        data={bots.data}
        keyExtractor={(bot) => bot.id}
        contentInsetAdjustmentBehavior="automatic"
        contentContainerStyle={{ paddingBottom: 96 }}
        refreshControl={
          <RefreshControl refreshing={bots.refreshing} onRefresh={bots.refresh} tintColor={theme.muted} />
        }
        ListEmptyComponent={
          bots.error ? (
            <View style={{ padding: 24, gap: 12 }}>
              <Notice error>{bots.error}</Notice>
              <Button label="Try again" kind="plain" onPress={bots.refresh} busy={bots.refreshing} />
            </View>
          ) : bots.data ? <Notice>No bots yet. Create the first one.</Notice> : <Loading />
        }
        renderItem={({ item: bot, index }) => (
          <Pressable
            accessibilityRole="button"
            onPress={() => router.push(`/bot/${bot.id}`)}
            onLongPress={() => more(bot)}
            android_ripple={{ color: `${theme.text}1f` }}
            style={styles.bot}
          >
            <Avatar shape={bot.avatar_shape} color={botColor(bot, index)} id={bot.id} index={index} size={54} />
            <View style={{ flex: 1, gap: 2 }}>
              <View style={{ flexDirection: 'row', gap: 8, alignItems: 'center' }}>
                <T bold numberOfLines={1} style={{ fontSize: 17, flexShrink: 1 }}>{bot.name}</T>
                {bot.shared && <T size="tiny" color={theme.muted}>Shared</T>}
              </View>
              <T size="small" color={theme.secondary} numberOfLines={2}>
                {bot.last_reply_preview?.replace(/\s+/g, ' ').replace(/\*\*|`/g, '') || 'No messages yet'}
              </T>
            </View>
          </Pressable>
        )}
      />
      <Fab icon="plus" label="New bot" onPress={add} />
    </View>
  );
}

const styles = StyleSheet.create({
  bot: { flexDirection: 'row', alignItems: 'center', gap: 14, paddingHorizontal: 16, paddingVertical: 11 },
});
