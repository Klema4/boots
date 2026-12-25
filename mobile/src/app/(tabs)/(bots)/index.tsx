import { router } from 'expo-router';
import { RefreshControl, ScrollView, View } from 'react-native';
import { useApi, useResource } from '../../../lib/session';
import { botColor, theme, tones } from '../../../lib/theme';
import { shortTime } from '../../../lib/time';
import type { Bot } from '../../../lib/types';
import { Avatar } from '../../../ui/Avatar';
import { BotList, BotRow } from '../../../ui/BotRow';
import { FLOATING_BARS } from '../../../ui/native';
import { Empty, Fab, Failed, HAS_FAB, Header, IconButton, Loading, useUi } from '../../../ui/kit';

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
      <ScrollView
        contentInsetAdjustmentBehavior="automatic"
        contentContainerStyle={{ flexGrow: 1, padding: FLOATING_BARS ? 16 : 12, paddingTop: FLOATING_BARS ? 16 : 0 }}
        refreshControl={
          <RefreshControl refreshing={bots.refreshing} onRefresh={bots.refresh} tintColor={theme.muted} />
        }
      >
        {bots.data?.length ? (
          <BotList>
            {bots.data.map((bot, index) => {
              const color = botColor(bot, index);
              return (
                <BotRow
                  key={bot.id}
                  avatar={(size) => <Avatar shape={bot.avatar_shape} color={color} id={bot.id} index={index} size={size} />}
                  tones={tones(color)}
                  name={bot.name}
                  shared={bot.shared}
                  preview={bot.last_reply_preview?.replace(/\s+/g, ' ').replace(/\*\*|`/g, '') || 'No messages yet'}
                  time={bot.last_reply_at ? shortTime(bot.last_reply_at) : undefined}
                  onPress={() => router.push(`/bot/${bot.id}`)}
                  onLongPress={() => more(bot)}
                />
              );
            })}
          </BotList>
        ) : bots.error ? <Failed from={bots} /> : bots.data ? (
          <Empty icon="chat" title="No bots yet" action={{ label: 'Create a bot', onPress: add }}>
            Give each one a name, a look and a job.
          </Empty>
        ) : <Loading />}
      </ScrollView>
      <Fab icon="plus" label="New bot" onPress={add} />
    </View>
  );
}
