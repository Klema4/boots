import { router, useFocusEffect } from 'expo-router';
import { useCallback } from 'react';
import { ScrollView, View } from 'react-native';
import { nextRun, repeats, routineState } from '../../../lib/routine';
import { useApi, useResource } from '../../../lib/session';
import { botColor, useLook } from '../../../lib/theme';
import { Avatar } from '../../../ui/Avatar';
import { FLOATING_BARS } from '../../../ui/native';
import { Card, Empty, Failed, Header, Loading, Refresh, Row, count, useTabInset } from '../../../ui/kit';

const STATES = { running: 'Running now', queued: 'Starting soon', paused: 'Paused', finished: 'Finished' };

export default function Routines() {
  const api = useApi();
  const tabInset = useTabInset();
  const { theme, tones } = useLook();
  const bots = useResource('bots', api.bots, ['bots']);
  const routines = useResource('routines', api.routines, ['routines', 'bots']);
  useFocusEffect(useCallback(() => void routines.reload(), [routines.reload]));
  const cards = routines.data?.map((routine) => {
    const index = bots.data?.findIndex((b) => b.id === routine.bot_id) ?? -1;
    const bot = bots.data?.[index];
    const state = routineState(routine);
    const next = nextRun(routine);
    const row = (
      <Row
        key={routine.id}
        left={<Avatar shape={bot?.avatar_shape} color={botColor(bot, index)} id={bot?.id} index={index} size={FLOATING_BARS ? 44 : 52} />}
        title={routine.spec.title}
        subtitle={`${repeats(routine.spec)}\n${state === 'active' ? `Next: ${next}` : STATES[state]}`}
        lines={3}
        onPress={() => router.push(`/routine/${routine.id}`)}
      />
    );
    return FLOATING_BARS ? row : <Card key={routine.id} color={tones(botColor(bot, index)).card}>{row}</Card>;
  });
  return (
    <View style={{ flex: 1, backgroundColor: theme.bg }}>
      <Header title="Routines" subtitle={count(routines.data?.length, 'routine')} back={false} />
      <ScrollView
        contentInsetAdjustmentBehavior="automatic"
        contentContainerStyle={{ flexGrow: 1, padding: 16, paddingBottom: 16 + tabInset, gap: 12 }}
        refreshControl={<Refresh from={routines} />}
      >
        {/* One list on iOS, a card in the color of the bot on Android. */}
        {FLOATING_BARS && !!cards?.length ? <Card>{cards}</Card> : cards}
        {!routines.data?.length && (
          routines.error ? <Failed from={routines} />
            : routines.data ? (
              <Empty icon="clock" title="No routines yet">
                Ask any bot in a chat, for example “Every morning at 8, summarize my emails.”
              </Empty>
            ) : <Loading />
        )}
      </ScrollView>
    </View>
  );
}
