import { useKeepAwake } from 'expo-keep-awake';
import { useLocalSearchParams } from 'expo-router';
import { useCallback, useEffect, useRef, useState, type ComponentRef } from 'react';
import { AppState, Image, ScrollView, StyleSheet, TextInput, View, useWindowDimensions } from 'react-native';
import { Gesture, GestureDetector } from 'react-native-gesture-handler';
import { useApi, useResource } from '../../../lib/session';
import { useTheme } from '../../../lib/theme';
import type { Desktop } from '../../../lib/types';
import { Icon } from '../../../ui/icons';
import { useSideInsets } from '../../../ui/native';
import { Button, Card, CardBody, Empty, Failed, Heading, Loading, Row, Screen, T, useUi } from '../../../ui/kit';

const STATES: Record<string, string> = {
  running: 'Running', starting: 'Starting…', stopping: 'Turning off…', sleeping: 'Off',
  error: 'Not responding', not_set_up: 'Not set up',
};

export default function ComputerScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const api = useApi();
  const ui = useUi();
  const theme = useTheme();
  const computer = useResource(`computer:${id}`, () => api.computer(id));
  const [busy, setBusy] = useState(false);
  const [viewing, setViewing] = useState<string | null>(null);
  const c = computer.data;
  useEffect(() => {
    const timer = setInterval(() => {
      if (AppState.currentState === 'active' && !viewing) computer.reload();
    }, 4000);
    return () => clearInterval(timer);
  }, [computer.reload, viewing]);
  const act = async (action: () => Promise<unknown>) => {
    setBusy(true);
    await ui.attempt(action);
    await computer.reload();
    setBusy(false);
  };
  const end = useCallback((reason?: string) => {
    setViewing(null);
    if (reason) ui.toast(reason);
  }, [ui]);

  if (viewing) return <DesktopView bot={id} generation={viewing} onEnd={end} />;
  return (
    <Screen title="Computer">
      {!c ? (computer.error ? <Failed from={computer} /> : <Loading />) : !c.configured ? (
        <Empty
          icon="computer"
          title="No computer yet"
          action={{ label: 'Check again', busy: computer.refreshing, onPress: computer.refresh }}
        >
          Bots can browse the web, run programs and keep files on a computer of their own. Add one in the desktop app
          under Settings, Computers.
        </Empty>
      ) : (
        <>
          {!!c.preview && (
            <Image
              source={{ uri: `data:image/${c.preview.startsWith('iVBOR') ? 'png' : 'jpeg'};base64,${c.preview}` }}
              style={[styles.preview, { backgroundColor: theme.card }]}
              resizeMode="contain"
            />
          )}
          <Card>
            <Row
              left={<Icon name="computer" size={26} color={c.state === 'running' ? theme.green : c.state === 'error' ? theme.red : theme.muted} />}
              title={STATES[c.state] ?? c.state}
              subtitle={c.runtime}
            />
          </Card>
          {c.desktop && !!c.generation && (
            <Button label="Open desktop" icon="computer" onPress={() => setViewing(c.generation!)} />
          )}
          {!c.generation && <Button label="Turn on" busy={busy} onPress={() => act(() => api.wakeComputer(id))} />}
          {c.can_stop && !!c.generation && (
            <Button
              label="Turn off"
              kind="danger"
              busy={busy}
              onPress={() => ui.confirm('Turn off this computer? Running programs will be closed.', 'Turn off', () =>
                act(() => api.stopComputer(id, c.generation!)))}
            />
          )}
          {!!c.inventory && (
            <>
              <Heading>Files</Heading>
              <Card><CardBody><T size="small" color={theme.code} selectable>{c.inventory}</T></CardBody></Card>
            </>
          )}
        </>
      )}
    </Screen>
  );
}

// The guest screen size is fixed by the worker.
const WIDTH = 1152;
const HEIGHT = 720;

type InputEvent =
  | { type: 'pointer'; x: number; y: number; button: number; down: boolean }
  | { type: 'key'; key: string; ctrl: boolean; shift: boolean; alt: boolean };

const KEYS = [
  ['Esc', 'escape'], ['Tab', 'tab'], ['←', 'left'], ['↑', 'up'], ['↓', 'down'], ['→', 'right'], ['Del', 'delete'],
] as const;

const viewerId = () =>
  'xxxxxxxx-xxxx-4xxx-8xxx-xxxxxxxxxxxx'.replace(/x/g, () => Math.floor(Math.random() * 16).toString(16));

function DesktopView({ bot, generation, onEnd }: { bot: string; generation: string; onEnd: (reason?: string) => void }) {
  useKeepAwake();
  const theme = useTheme();
  const api = useApi();
  const window = useWindowDimensions();
  const sides = useSideInsets();
  const [frame, setFrame] = useState<string | null>(null);
  const [state, setState] = useState({ control: false, busy: false });
  const [ctrl, setCtrl] = useState(false);
  const events = useRef<InputEvent[]>([]);
  const pending = useRef<'take' | 'release' | null>(null);
  const keyboard = useRef<ComponentRef<typeof TextInput>>(null);
  const [typed, setTyped] = useState('');

  useEffect(() => {
    let open = true;
    let after = 0;
    let control = false;
    const viewer = viewerId();
    (async () => {
      let failures = 0;
      while (open) {
        if (AppState.currentState !== 'active') {
          // The server ends the control lease by itself after three seconds.
          await new Promise((resolve) => setTimeout(resolve, 500));
          continue;
        }
        const asked = pending.current;
        const mode = asked ?? (control ? 'control' : 'watch');
        const batch = mode === 'control' ? events.current.splice(0, 64) : [];
        try {
          const reply: Desktop = await api.desktop(bot, { viewer, mode, generation, after, events: batch });
          if (!open) break;
          failures = 0;
          if (pending.current === asked && !(asked === 'take' && reply.retry_take)) pending.current = null;
          after = reply.seq;
          control = reply.control;
          if (!control) events.current = [];
          if (reply.frame) setFrame(reply.frame);
          setState((s) => (s.control === reply.control && s.busy === reply.busy ? s : { control: reply.control, busy: reply.busy }));
        } catch (e) {
          // One lost request on a phone network is not the end of the session.
          if (open && ++failures >= 3) {
            open = false;
            onEnd(e instanceof Error ? e.message : 'The desktop session ended.');
          }
        }
        await new Promise((resolve) => setTimeout(resolve, 90));
      }
      api.desktop(bot, { viewer, mode: 'close', generation, after, events: [] }).catch(() => {});
    })();
    return () => {
      open = false;
    };
  }, [api, bot, generation, onEnd]);

  const scale = Math.min((window.width - sides.left - sides.right) / WIDTH, (window.height - (window.width > window.height ? 24 : 260)) / HEIGHT);
  const point = (x: number, y: number) => ({
    x: Math.max(0, Math.min(WIDTH - 1, Math.round(x / scale))),
    y: Math.max(0, Math.min(HEIGHT - 1, Math.round(y / scale))),
  });
  const push = (...next: InputEvent[]) => {
    if (state.control && events.current.length + next.length <= 60) events.current.push(...next);
  };
  const click = (x: number, y: number, button: number, times = 1) => {
    const at = point(x, y);
    for (let i = 0; i < times; i++) {
      push({ type: 'pointer', ...at, button, down: true }, { type: 'pointer', ...at, button, down: false });
    }
  };
  const key = (name: string) => {
    push({ type: 'key', key: name, ctrl, shift: false, alt: false });
    setCtrl(false);
  };

  const scrolled = useRef(0);
  const tap = Gesture.Tap().runOnJS(true).onEnd((e, ok) => ok && click(e.x, e.y, 1));
  const twice = Gesture.Tap().numberOfTaps(2).runOnJS(true).onEnd((e, ok) => ok && click(e.x, e.y, 1, 2));
  const hold = Gesture.LongPress().minDuration(450).runOnJS(true).onStart((e) => click(e.x, e.y, 3));
  const drag = Gesture.Pan().maxPointers(1).minDistance(8).runOnJS(true)
    .onStart((e) => push({ type: 'pointer', ...point(e.x - e.translationX, e.y - e.translationY), button: 1, down: true }))
    // Button 0 only moves the pointer.
    .onUpdate((e) => {
      const at = point(e.x, e.y);
      const last = events.current[events.current.length - 1];
      if (last?.type === 'pointer' && last.button === 0) Object.assign(last, at);
      else push({ type: 'pointer', ...at, button: 0, down: false });
    })
    .onEnd((e) => push({ type: 'pointer', ...point(e.x, e.y), button: 1, down: false }));
  const scroll = Gesture.Pan().minPointers(2).runOnJS(true)
    .onStart(() => {
      scrolled.current = 0;
    })
    .onUpdate((e) => {
      const steps = Math.trunc((e.translationY - scrolled.current) / 22);
      if (!steps) return;
      scrolled.current += steps * 22;
      click(e.x, e.y, steps > 0 ? 4 : 5, Math.min(Math.abs(steps), 5));
    });
  const gesture = Gesture.Race(scroll, drag, hold, Gesture.Exclusive(twice, tap));

  return (
    <Screen full title="Desktop" subtitle={state.control ? 'You are in control' : state.busy ? 'Someone else is in control' : 'Watching'}>
      <View style={{ marginHorizontal: -16, alignItems: 'center' }}>
        <GestureDetector gesture={gesture}>
          <View collapsable={false} style={{ width: WIDTH * scale, height: HEIGHT * scale, backgroundColor: theme.card }}>
            {frame ? (
              <Image
                source={{ uri: `data:image/jpeg;base64,${frame}` }}
                style={StyleSheet.absoluteFill}
                fadeDuration={0}
                accessibilityLabel="Computer screen"
              />
            ) : <Loading />}
          </View>
        </GestureDetector>
      </View>
      <View style={{ flexDirection: 'row', gap: 8, flexWrap: 'wrap' }}>
        <Button
          wide={false}
          label={state.control ? 'Let go' : 'Take control'}
          kind={state.control ? 'plain' : 'filled'}
          disabled={!frame || (state.busy && !state.control)}
          onPress={() => {
            pending.current = state.control ? 'release' : 'take';
          }}
        />
        {state.control && <Button wide={false} label="Keyboard" kind="plain" icon="keyboard" onPress={() => keyboard.current?.focus()} />}
        <Button wide={false} label="Close" kind="plain" onPress={() => onEnd()} />
      </View>
      {state.control && (
        <>
          <ScrollView horizontal keyboardShouldPersistTaps="always" showsHorizontalScrollIndicator={false} contentContainerStyle={{ gap: 6 }}>
            <Button wide={false} label="Ctrl" kind={ctrl ? 'filled' : 'plain'} onPress={() => setCtrl(!ctrl)} />
            {KEYS.map(([label, name]) => <Button wide={false} key={name} label={label} kind="plain" onPress={() => key(name)} />)}
          </ScrollView>
          <T size="tiny" color={theme.muted}>Tap to click, hold for a right click, drag with two fingers to scroll.</T>
        </>
      )}
      <TextInput
        ref={keyboard}
        value={typed}
        style={styles.keyboard}
        autoCapitalize="none"
        autoCorrect={false}
        autoComplete="off"
        spellCheck={false}
        // This type turns off prediction, so letters arrive one by one.
        keyboardType="visible-password"
        blurOnSubmit={false}
        onSubmitEditing={() => key('enter')}
        onKeyPress={({ nativeEvent }) => {
          if (nativeEvent.key === 'Backspace') key('backspace');
        }}
        onChangeText={(text) => {
          for (const char of text) key(char === ' ' ? 'space' : char);
          setTyped('');
        }}
      />
    </Screen>
  );
}

const styles = StyleSheet.create({
  preview: { width: '100%', aspectRatio: WIDTH / HEIGHT, borderRadius: 26 },
  keyboard: { position: 'absolute', width: 1, height: 1, opacity: 0 },
});
