import { router, useFocusEffect, useLocalSearchParams } from 'expo-router';
import { useCallback, useState } from 'react';
import { matchingModels, providerName, routeName, type ChatRoute, type Providers } from '../lib/models';
import { useSelection } from '../lib/selection';
import { useApi, useResource } from '../lib/session';
import { useTheme } from '../lib/theme';
import { Icon } from '../ui/icons';
import { Button, Card, Failed, Field, Heading, Loading, Notice, Refresh, Row, Screen, SearchField, Toggle, useUi } from '../ui/kit';

export default function Models() {
  const { bot } = useLocalSearchParams<{ bot?: string }>();
  const api = useApi();
  const providers = useResource('providers', api.providers, ['providers']);
  useFocusEffect(useCallback(() => {
    void providers.reload();
  }, [providers.reload]));
  const data = providers.data;
  return (
    <Screen title={bot ? 'Choose model' : 'Models'} refresh={<Refresh from={providers} />}>
      {providers.error ? <Failed from={providers} /> : !data ? <Loading /> : bot
        ? <Picker id={bot} info={data} />
        : <Settings info={data} reload={providers.reload} />}
    </Screen>
  );
}

function Picker({ id, info }: { id: string; info: Providers }) {
  const api = useApi();
  const ui = useUi();
  const theme = useTheme();
  const bots = useResource('bots', api.bots, ['bots']);
  const bot = bots.data?.find((b) => b.id === id);
  const own = !!bot?.owned && !bot.shared;
  const { route, select } = useSelection(id);
  const [expanded, setExpanded] = useState<string | null>(
    route?.source === 'personal' ? route.key_id : info.allowed_models.length ? 'server' : null,
  );
  const choose = async (choice?: ChatRoute) => {
    if (await ui.attempt(() => select(choice))) router.back();
  };
  const check = <Icon name="check" color={theme.accent} />;
  return (
    <>
      <Card>
        <Row title="Boots server" subtitle="Use the bot’s default model" onPress={() => choose()} right={!route ? check : null} />
        {!!route && <Row title="Current choice" subtitle={routeName(route, info)} lines={3} />}
      </Card>
      {own && (
        <>
          <Heading>On your computer</Heading>
          <Card>
            {info.desktop.map((provider) => (
              <Row key={provider} title={providerName(provider)}
                left={<Icon name="computer" />}
                subtitle={provider === 'Antigravity' ? 'Text only' : 'Uses your sign-in on the computer'}
                onPress={() => choose({ source: 'desktop', provider })}
                right={route?.source === 'desktop' && route.provider === provider ? check : null} />
            ))}
            {!info.desktop.length && (
              <Row title="No computer connected" lines={4}
                subtitle="Open Boots on your computer and enable Use on my phone in Settings → Models." />
            )}
          </Card>
        </>
      )}
      <Heading>OpenRouter</Heading>
      <Card>
        {info.server && <Row title="Server credits"
          subtitle={info.allowed_models.length ? `${info.allowed_models.length} allowed` : 'All models'}
          onPress={() => setExpanded(expanded === 'server' ? null : 'server')}
          right={<Icon name={expanded === 'server' ? 'down' : 'next'} />} />}
        {own && info.keys.map(({ id, label }) => (
          <Row key={id} title={label} subtitle="Personal key" onPress={() => setExpanded(expanded === id ? null : id)}
            right={<Icon name={expanded === id ? 'down' : 'next'} />} />
        ))}
        <Row title="Provider settings" onPress={() => router.push('/models')} />
      </Card>
      {expanded === 'server' && info.server && (
        <Catalog key="server" title="Server credits" ids={info.allowed_models} full={false}
          selected={route?.source === 'server' ? [route.model] : []}
          pick={(model) => choose({ source: 'server', model })} />
      )}
      {own && info.keys.filter((k) => k.id === expanded).map((key) => (
        <Catalog key={key.id} title={`Personal · ${key.label}`} full
          selected={route?.source === 'personal' && route.key_id === key.id ? [route.model] : []}
          pick={(model) => choose({ source: 'personal', key_id: key.id, model })} />
      ))}
    </>
  );
}

function Catalog({ title, ids, full, selected, pick, multiple }: {
  title: string; ids?: string[]; full: boolean; selected: string[]; pick: (model: string) => void; multiple?: boolean;
}) {
  const api = useApi();
  const theme = useTheme();
  const [query, setQuery] = useState('');
  const [limit, setLimit] = useState(20);
  const catalog = useResource(full ? 'models:full' : 'models', full ? api.allModels : api.models, full ? [] : ['providers']);
  const available = ids?.length ? ids : catalog.data;
  const current = multiple ? selected : selected.filter((id) => available?.includes(id));
  const list = [...new Set([...current, ...(available ?? [])])];
  const matches = matchingModels(list, query);
  return (
    <>
      <Heading>{title}</Heading>
      {list.length > 7 && <SearchField label="Search models" value={query} onChangeText={(text) => { setQuery(text); setLimit(20); }} />}
      {catalog.error && !ids?.length ? <Failed from={catalog} /> : !available ? <Loading /> :
        matches.length === 0 ? <Notice>No matching models</Notice> : (
          <Card>
            {matches.slice(0, limit).map((model) => (
              <Row key={model} title={model.split('/').slice(1).join('/') || model} subtitle={model} lines={3}
                right={selected.includes(model) ? <Icon name="check" color={theme.accent} /> : null}
                onPress={() => pick(model)} />
            ))}
            {matches.length > limit && <Row title="Show more models" onPress={() => setLimit(limit + 20)} />}
          </Card>
        )}
    </>
  );
}

function Settings({ info, reload }: { info: Providers; reload: () => Promise<void> }) {
  const api = useApi();
  const ui = useUi();
  const theme = useTheme();
  const members = useResource('members', api.members, ['members']);
  const admin = members.data?.some((m) => m.me && m.admin);
  const [label, setLabel] = useState('');
  const [secret, setSecret] = useState('');
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState<string[] | null>(null);
  const [limited, setLimited] = useState<boolean | null>(null);
  const selected = draft ?? info.allowed_models;
  const restricting = limited ?? info.allowed_models.length > 0;
  const save = async (action: () => Promise<unknown>) => {
    setBusy(true);
    if (await ui.attempt(action)) {
      await reload();
      ui.toast('Saved');
    }
    setBusy(false);
  };
  const add = () => save(async () => {
    await api.addModelKey(label.trim(), secret.trim());
    setLabel('');
    setSecret('');
  });
  const policy = () => save(async () => {
    await api.allowModels(restricting ? selected : []);
    setDraft(null);
    setLimited(null);
  });
  return (
    <>
      <Heading>Personal OpenRouter keys</Heading>
      {!!info.keys.length && <Card>
        {info.keys.map((key) => (
          <Row key={key.id} title={key.label} subtitle="Only your account" right={<Icon name="trash" color={theme.red} />}
            onPress={busy ? undefined : () => ui.confirm(`Remove “${key.label}” from Boots?`, 'Remove', () => save(() => api.removeModelKey(key.id)))} />
        ))}
      </Card>}
      <Field label="Key name" value={label} onChangeText={setLabel} maxLength={48} placeholder="Personal" />
      <Field label="OpenRouter API key" secureTextEntry autoCorrect={false} autoCapitalize="none" maxLength={512}
        value={secret} onChangeText={setSecret} hint="Stored encrypted on your Boots server. Use a server you trust." />
      <Button label="Add key" busy={busy} disabled={!label.trim() || secret.trim().length < 12} onPress={add} />
      <Heading>Connected computers</Heading>
      <Card>
        <Row title={info.desktop.map(providerName).join(', ') || 'No computer connected'} lines={4}
          subtitle="On your computer, enable Use on my phone in Settings → Models. In private chats, tap + and choose Models." />
      </Card>
      {admin && info.server && (
        <>
          <Heading>Server OpenRouter</Heading>
          <Card>
            <Toggle label="Limit server models" value={restricting} disabled={busy}
              hint={restricting ? 'Only selected models can use the server key. The first is the fallback.' : 'Everyone can spend server credits on any model.'}
              onChange={(on) => { setDraft(selected); setLimited(on); }} />
          </Card>
          <Button label="Save access" busy={busy} disabled={restricting ? !selected.length : !info.allowed_models.length}
            onPress={() => restricting ? policy() : ui.confirm('Allow all models on the server key?', 'Allow all', policy)} />
          {restricting && <Catalog title={`${selected.length} selected`} full multiple selected={selected}
            pick={(id) => setDraft(selected.includes(id) ? selected.filter((m) => m !== id) : [...selected, id])} />}
        </>
      )}
    </>
  );
}
