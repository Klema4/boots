import { useState } from 'react';
import { Linking } from 'react-native';
import { useApi, useResource } from '../lib/session';
import { useTheme } from '../lib/theme';
import type { Discord } from '../lib/types';
import { Button, Card, CardBody, Heading, Row, T, Toggle, useUi } from './kit';

/** Talking to bots on Discord through the user's own app. */
export function DiscordChat() {
  const api = useApi();
  const ui = useUi();
  const theme = useTheme();
  const discord = useResource('discord', api.discord);
  const bots = useResource('bots', api.bots);
  const [connecting, setConnecting] = useState(false);
  const d = discord.data;
  if (!d) return null;

  const save = async (body: Partial<Discord>) => {
    setConnecting(!!body.enabled);
    await ui.attempt(() => api.saveDiscord(body));
    await discord.reload();
    setConnecting(false);
  };
  const bot = bots.data?.find((b) => b.id === d.bot_id);
  const state = connecting ? 'Connecting…'
    : !d.enabled ? 'Write to your bots in private messages, by mentioning them or with /ask.'
    : d.problem ?? (d.online ? `Connected. Bots answer only ${d.user_name}.` : 'Connecting…');
  return (
    <>
      <Heading>Chat on Discord</Heading>
      <Card>
        <Toggle
          label="Chat with bots"
          hint={state}
          value={connecting || d.enabled}
          disabled={connecting}
          onChange={(enabled) => save({ enabled })}
        />
        {d.enabled && (
          <Row
            title="Who answers"
            subtitle={bot?.name}
            onPress={() => ui.sheet('Who answers', (bots.data ?? []).map((b) => ({
              label: b.name, selected: b.id === d.bot_id, onPress: () => save({ bot_id: b.id }),
            })))}
          />
        )}
        {d.enabled && (
          <Toggle
            label="Send routine results"
            hint="They come as private messages."
            value={d.routines}
            onChange={(routines) => save({ routines })}
          />
        )}
      </Card>
      {d.enabled && (
        <>
          <Card>
            <CardBody>
              <T size="small" color={theme.secondary}>
                Add the app to a server to write to it there. Add it to your account to use its commands anywhere.
              </T>
            </CardBody>
          </Card>
          <Button label="Add to a server" onPress={() => Linking.openURL(d.server_url!).catch(() => {})} />
          <Button label="Add to my account" kind="plain" onPress={() => Linking.openURL(d.account_url!).catch(() => {})} />
        </>
      )}
    </>
  );
}
