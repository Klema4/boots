import { router, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { View } from 'react-native';
import { plain } from '../../lib/protocol';
import { nextRun, ranAt, repeats, routineState, type RoutineState } from '../../lib/routine';
import { useApi, useResource } from '../../lib/session';
import { botColor, useLook, useTheme, type Tones } from '../../lib/theme';
import type { Routine, RoutineRun } from '../../lib/types';
import { Avatar } from '../../ui/Avatar';
import { Cookie } from '../../ui/Cookie';
import { Icon } from '../../ui/icons';
import { Flip } from '../../ui/motion';
import { FLOATING_BARS } from '../../ui/native';
import {
  Button, Card, CardBody, Empty, Failed, Heading, IconButton, Loading, Row, Screen, T, Toggle, useUi,
} from '../../ui/kit';

const STATES: Record<RoutineState, [label: string, color: 'blue' | 'green' | 'muted']> = {
  running: ['Running now', 'blue'],
  queued: ['Starting…', 'blue'],
  active: ['Active', 'green'],
  paused: ['Paused', 'muted'],
  finished: ['Finished', 'muted'],
};

export default function RoutineDetail() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const api = useApi();
  const ui = useUi();
  const { theme, tones } = useLook();
  const bots = useResource('bots', api.bots, ['bots']);
  const routines = useResource('routines', api.routines, ['routines', 'bots']);
  const runs = useResource(`runs:${id}`, () => api.routineRuns(id), ['routines']);
  // Stays on the screen while it closes.
  const [deleted, setDeleted] = useState<Routine | null>(null);
  const routine = deleted ?? routines.data?.find((r) => r.id === id);
  if (!routine) {
    return (
      <Screen title="Routine">
        {routines.data ? <Empty icon="clock" title="This routine was deleted" />
          : routines.error ? <Failed from={routines} /> : <Loading />}
      </Screen>
    );
  }
  const { spec } = routine;
  const index = bots.data?.findIndex((b) => b.id === routine.bot_id) ?? -1;
  const bot = bots.data?.[index];
  const color = botColor(bot, index);
  const t = tones(color);
  const state = routineState(routine);
  const [label, dot] = STATES[state];
  const busy = state === 'running' || state === 'queued';
  const next = nextRun(routine);
  const control = (action: 'pause' | 'resume' | 'run' | 'delete') =>
    ui.attempt(async () => {
      await api.controlRoutine(id, action);
      await routines.reload();
    });
  const remove = async () => {
    setDeleted(routine);
    if (await control('delete')) router.back();
    else setDeleted(null);
  };
  const avatar = (size: number) => (
    <Avatar shape={bot?.avatar_shape} color={color} id={bot?.id} index={index} size={size} />
  );
  return (
    <Screen
      title=""
      right={
        <IconButton
          icon="trash"
          label="Delete routine"
          background={FLOATING_BARS ? undefined : theme.card}
          disabled={state === 'running'}
          onPress={() => ui.confirm(`“${spec.title}” will not run again.`, 'Delete routine', remove)}
        />
      }
      footer={
        <Button
          label={busy ? label : 'Run now'}
          icon={busy ? undefined : 'play'}
          color={t.mine}
          disabled={busy}
          onPress={() => control('run')}
        />
      }
    >
      <View style={{ alignItems: 'center', gap: 10, paddingBottom: 4, paddingHorizontal: 12 }}>
        {FLOATING_BARS ? avatar(84) : <Cookie color={t.top} size={128} turning={busy}>{avatar(74)}</Cookie>}
        <T bold size="headline" accessibilityRole="header" style={{ textAlign: 'center' }}>{spec.title}</T>
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: theme[dot] }} />
          <T size="small" color={theme.secondary}>{label}</T>
        </View>
      </View>

      <Heading>{spec.reminder ? 'Message it sends' : 'What it does'}</Heading>
      <Card color={t.card}>
        <CardBody><T selectable>{spec.prompt.trim()}</T></CardBody>
        {!!spec.write_tools?.length && (
          <CardBody>
            <T size="small" color={theme.secondary}>
              May also make changes: {spec.write_tools.map((name) => name.replace(/_+/g, ' ')).join(', ')}
            </T>
          </CardBody>
        )}
        {bot && (
          <Row
            left={avatar(36)}
            title={bot.name}
            subtitle={spec.reminder ? 'Sends it to your chat' : 'Sends the result to your chat'}
            onPress={() => router.push(`/bot/${bot.id}${routine.session_id ? `?session=${routine.session_id}` : ''}`)}
          />
        )}
      </Card>

      <Heading>When</Heading>
      <Card color={t.card}>
        <CardBody>
          <View style={{ gap: 2 }}>
            <T bold>{repeats(spec)}</T>
            {!routine.paused && !!next && <T size="small" color={theme.secondary}>Next run: {next}</T>}
          </View>
        </CardBody>
        {(!!routine.paused || !!next) && (
          <Toggle
            label="Run on schedule"
            hint={routine.paused ? 'Paused until you turn it on' : undefined}
            color={t.mine}
            value={!routine.paused}
            disabled={busy}
            onChange={(on) => control(on ? 'resume' : 'pause')}
          />
        )}
      </Card>

      <Heading>Recent runs</Heading>
      <Card color={t.card}>
        {runs.data?.length ? runs.data.slice(0, 5).map((run) => <Run key={run.id} run={run} tones={t} />) : (
          <CardBody>
            <T size="small" color={theme.secondary}>
              {runs.data ? 'It has not run yet.' : runs.error ?? 'Loading…'}
            </T>
          </CardBody>
        )}
      </Card>
    </Screen>
  );
}

/** One run. A tap shows the whole result. */
function Run({ run, tones: t }: { run: RoutineRun; tones: Tones }) {
  const theme = useTheme();
  const [open, setOpen] = useState(false);
  const failed = run.status === 'failed';
  const running = run.status === 'running';
  const result = plain(run.result);
  return (
    <Row
      left={<Icon name={running ? 'clock' : failed ? 'close' : 'check'} size={20} color={running ? t.mine : failed ? theme.red : theme.green} />}
      title={ranAt(run.started_at)}
      subtitle={result || (running ? 'Running now' : failed ? 'It did not finish.' : null)}
      lines={open ? 0 : 2}
      right={result ? (
        <Flip open={open}><Icon name="down" size={16} color={theme.muted} /></Flip>
      ) : null}
      onPress={result ? () => setOpen(!open) : undefined}
    />
  );
}
