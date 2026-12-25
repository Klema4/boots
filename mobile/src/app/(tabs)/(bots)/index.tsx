import { router } from 'expo-router';
import { ScrollView, View } from 'react-native';
import { useApi, useResource } from '../../../lib/session';
import { botColor, useLook } from '../../../lib/theme';
import { shortTime } from '../../../lib/time';
import type { Bot } from '../../../lib/types';
import { Avatar } from '../../../ui/Avatar';
import { BotList, BotRow } from '../../../ui/BotRow';
import { FLOATING_BARS } from '../../../ui/native';
import { Empty, Fab, Failed, HAS_FAB, Header, IconButton, Loading, Refresh, count, useTabInset, useUi } from '../../../ui/kit';

export default function Bots() {
  const api = useApi();
  const ui = useUi();
  const { theme, tones } = useLook();
  const tabInset = useTabInset();
  const bots = useResource('bots', api.bots, ['bots', 'chat', 'members']);

  const add = () => router.push('/bot/new/edit');
  const more = (bot: Bot) => {
    if (!bot.owned) return;
    ui.sheet(bot.name, [
      { label: 'Edit', hint: 'Name, look and instructions', icon: 'gear', onPress: () => router.push(`/bot/${bot.id}/edit`) },
      { label: 'Memories', hint: `What ${bot.name} remembers`, icon: 'brain', onPress: () => router.push(`/bot/${bot.id}/memories`) },
      ...(bot.shared ? [] : [
        { label: 'Computer', hint: `See what ${bot.name} is doing`, icon: 'computer' as const, onPress: () => router.push(`/bot/${bot.id}/computer`) },
      ]),
    ]);
  };

  return (
    <View style={{ flex: 1, backgroundColor: theme.bg }}>
      <Header
        title="Boots"
        subtitle={count(bots.data?.length, 'bot')}
        back={false}
        right={!HAS_FAB && <IconButton icon="plus" label="New bot" onPress={add} />}
      />
      <ScrollView
        contentInsetAdjustmentBehavior="automatic"
        contentContainerStyle={{ flexGrow: 1, padding: 16, paddingTop: FLOATING_BARS ? 16 : 4, paddingBottom: 16 + tabInset }}
        refreshControl={<Refresh from={bots} />}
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
