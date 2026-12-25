import { router } from 'expo-router';
import { useState } from 'react';
import { RefreshControl, ScrollView, View } from 'react-native';
import { useApi, useResource } from '../../lib/session';
import { botColor, theme } from '../../lib/theme';
import type { Routine } from '../../lib/types';
import { Avatar } from '../../ui/Avatar';
import { Button, Card, CardBody, Header, Loading, Notice, Row, T, useUi } from '../../ui/kit';

const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

function when({ spec: { schedule: s } }: Routine) {
  const at = s.times.join(', ');
  switch (s.repeat) {
    case 'once': return `Once on ${s.start} at ${at}`;
    case 'weekly': return `${(s.weekdays ?? []).map((d) => DAYS[d - 1]).join(', ') || 'Weekly'} at ${at}`;
    case 'monthly': return `Monthly on day ${Number(s.start.slice(8))} at ${at}`;
    default: return `Daily at ${at}`;
  }
}

export default function Routines() {
  const api = useApi();
  const bots = useResource('bots', api.bots, ['bots']);
  const routines = useResource('routines', api.routines, ['routines', 'bots']);
  const [open, setOpen] = useState<string | null>(null);
  return (
    <View style={{ flex: 1 }}>
      <Header title="Routines" back={false} />
      <ScrollView
        contentInsetAdjustmentBehavior="automatic"
        contentContainerStyle={{ padding: 16, gap: 12 }}
        refreshControl={
          <RefreshControl refreshing={routines.refreshing} onRefresh={routines.refresh} tintColor={theme.muted} />
        }
      >
        {routines.data?.map((routine) => {
          const index = bots.data?.findIndex((b) => b.id === routine.bot_id) ?? -1;
          const bot = bots.data?.[index];
          const state = routine.status === 'running' ? 'Running now'
            : routine.queued ? 'Starting soon'
            : routine.paused ? 'Paused'
            : routine.next ? `Next ${routine.next}` : 'Finished';
          return (
            <Card key={routine.id}>
              <Row
                left={<Avatar shape={bot?.avatar_shape} color={botColor(bot, index)} id={bot?.id} index={index} size={44} />}
                title={routine.spec.title}
                subtitle={`${when(routine)}\n${state}`}
                lines={3}
                onPress={() => setOpen(open === routine.id ? null : routine.id)}
              />
              {open === routine.id && <Details routine={routine} reload={routines.reload} />}
            </Card>
          );
        })}
        {!routines.data?.length && (
          routines.error ? <Notice error>{routines.error}</Notice>
            : routines.data ? (
              <Notice>No routines yet. Ask any bot in a chat, for example “Every morning at 8, summarize my emails.”</Notice>
            ) : <Loading />
        )}
      </ScrollView>
    </View>
  );
}

function Details({ routine, reload }: { routine: Routine; reload: () => Promise<void> }) {
  const api = useApi();
  const ui = useUi();
  const runs = useResource(`runs:${routine.id}`, () => api.routineRuns(routine.id), ['routines']);
  const control = (action: 'pause' | 'resume' | 'run' | 'delete') =>
    ui.attempt(async () => {
      await api.controlRoutine(routine.id, action);
      await reload();
    });
  const busy = routine.status === 'running';
  return (
    <CardBody>
      <T size="small" color={theme.secondary}>{routine.spec.prompt}</T>
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
        <Button wide={false} label="Run now" kind="plain" icon="play" disabled={busy || !!routine.queued} onPress={() => control('run')} />
        <Button
          wide={false}
          label={routine.paused ? 'Resume' : 'Pause'}
          kind="plain"
          icon={routine.paused ? 'play' : 'pause'}
          disabled={busy}
          onPress={() => control(routine.paused ? 'resume' : 'pause')}
        />
        {!!routine.session_id && (
          <Button
            wide={false}
            label="Open chat"
            kind="plain"
            icon="chat"
            onPress={() => router.push(`/bot/${routine.bot_id}?session=${routine.session_id}`)}
          />
        )}
        <Button
          wide={false}
          label="Delete"
          kind="danger"
          disabled={busy}
          onPress={() => ui.confirm(`Delete “${routine.spec.title}”?`, 'Delete routine', () => control('delete'))}
        />
      </View>
      {!!runs.data?.length && <T size="small" bold>Recent runs</T>}
      {runs.data?.slice(0, 5).map((run) => (
        <View key={run.id} style={{ gap: 2 }}>
          <T size="tiny" color={run.status === 'failed' ? theme.red : theme.muted}>
            {new Date(run.started_at * 1000).toLocaleString()} · {run.status}
          </T>
          {!!run.result.trim() && <T size="small" numberOfLines={4}>{run.result.trim()}</T>}
        </View>
      ))}
    </CardBody>
  );
}
