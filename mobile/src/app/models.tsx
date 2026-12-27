import { router, useFocusEffect, useLocalSearchParams } from 'expo-router';
import { useCallback, useState } from 'react';
import { canSaveModelKey, acceptsModelId, validModelId, keyProvider, matchingModels, type ModelKey, providerName, routeName, type ChatRoute, type Providers } from '../lib/models';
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
                subtitle={provider === 'Antigravity' ? 'Text only' : 'Uses the model selected on your computer or its default'}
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
      <Heading>Model providers</Heading>
      <Card>
        {info.server && <Row title="Server OpenRouter"
          subtitle={info.allowed_models.length ? `${info.allowed_models.length} allowed` : 'All models'}
          onPress={() => setExpanded(expanded === 'server' ? null : 'server')}
          right={<Icon name={expanded === 'server' ? 'down' : 'next'} />} />}
        {own && info.keys.map((key) => (
          <Row key={key.id} title={key.label} subtitle={keyProvider(info, key)} onPress={() => setExpanded(expanded === key.id ? null : key.id)}
            right={<Icon name={expanded === key.id ? 'down' : 'next'} />} />
        ))}
        <Row title="Provider settings" onPress={() => router.push('/models')} />
      </Card>
      {expanded === 'server' && info.server && (
        <Catalog key="server" title="Server OpenRouter" ids={info.allowed_models} full={false}
          selected={route?.source === 'server' ? [route.model] : []}
          pick={(model) => choose({ source: 'server', model })} />
      )}
      {own && info.keys.filter((k) => k.id === expanded).map((key) => (
        <Catalog key={key.id} title={`${keyProvider(info, key)} · ${key.label}`} full account={key}
          selected={route?.source === 'personal' && route.key_id === key.id ? [route.model] : []}
          pick={(model) => choose({ source: 'personal', key_id: key.id, model })} />
      ))}
    </>
  );
}

function Catalog({ title, ids, full, selected, pick, multiple, account }: {
  account?: ModelKey;
  title: string; ids?: string[]; full: boolean; selected: string[]; pick: (model: string) => void; multiple?: boolean;
}) {
  const api = useApi();
  const theme = useTheme();
  const [query, setQuery] = useState('');
  const [limit, setLimit] = useState(20);
  const personal = account?.provider && account.provider !== 'openrouter' ? account : undefined;
  const manual = acceptsModelId(account?.provider);
  const catalog = useResource(personal ? `models:key:${personal.id}` : full ? 'models:full' : 'models',
    personal ? () => api.keyModels(personal.id) : full ? api.allModels : api.models, full ? [] : ['providers']);
  const available = ids?.length ? ids : catalog.data;
  const current = multiple ? selected : selected.filter((id) => available?.includes(id));
  const list = [...new Set([...current, ...(available ?? [])])];
  const matches = matchingModels(list, query);
  return (
    <>
      <Heading>{title}</Heading>
      {(manual || list.length > 7) && <SearchField label={manual ? "Search or enter a model ID" : "Search models"} value={query} onChangeText={(text) => { setQuery(text); setLimit(20); }} />}
      {manual && validModelId(query.trim()) && !list.includes(query.trim()) &&
        <Button label={`Use ID · ${query.trim()}`} onPress={() => pick(query.trim())} />}
      {manual && (catalog.error || available?.length === 0)
        ? <Notice>No catalog. Check the key or enter a model ID above.</Notice>
        : catalog.error && !ids?.length ? <Failed from={catalog} /> : !available ? <Loading /> :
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
  const [provider, setProvider] = useState('openrouter');
  const current = info.api?.find((item) => item.id === provider);
  const anonymous = provider === 'kilo-free';
  const [base, setBase] = useState('');
  const [tools, setTools] = useState(true);
  const [choosing, setChoosing] = useState(false);
  const [search, setSearch] = useState('');
  useFocusEffect(useCallback(() => () => { setSecret(''); setBase(''); }, []));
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
    const key = secret.trim();
    setSecret('');
    await api.connectProvider(provider, label.trim(), key, tools, current?.custom ? base.trim() : undefined);
    setLabel('');
    setBase('');
  });
  const policy = () => save(async () => {
    await api.allowModels(restricting ? selected : []);
    setDraft(null);
    setLimited(null);
  });
  return (
    <>
      <Heading>Personal model providers</Heading>
      {!!info.keys.length && <Card>
        {info.keys.map((key) => (
          <Row key={key.id} title={key.label} subtitle={keyProvider(info, key)} right={<Icon name="trash" color={theme.red} />}
            onPress={busy ? undefined : () => ui.confirm(`Remove “${key.label}” from Boots?`, 'Remove', () => save(() => api.removeModelKey(key.id)))} />
        ))}
      </Card>}
      <Card>
        <Row title="Provider" subtitle={current?.name ?? 'Update your Boots server to add providers'}
          right={<Icon name={choosing ? 'down' : 'next'} />}
          onPress={busy || !info.api ? undefined : () => { setChoosing(!choosing); setSearch(''); }} />
      </Card>
      {choosing ? <>
        <SearchField label="Search providers" value={search} onChangeText={setSearch} />
        <Card>
          {info.api?.filter((p) => matchingModels([`${p.name} ${p.id}`], search).length).map((p) =>
            <Row key={p.id} title={p.name} right={p.id === provider ? <Icon name="check" color={theme.accent} /> : null}
              onPress={() => {
                if (p.id !== provider) {
                  setSecret(''); setBase(''); setTools(p.id !== 'sonar' && p.id !== 'kilo-free'); setProvider(p.id);
                }
                setChoosing(false);
              }} />)}
        </Card>
      </> : !anonymous && !canSaveModelKey(api.credentials.server) ? (
        <Notice>Save keys over HTTPS or on the computer running your Boots server. You can still select saved connections or use Kilo Free.</Notice>
      ) : current && <>
        <Notice>{current.hint}</Notice>
        {current.custom && <Field label="HTTPS base URL" value={base} onChangeText={setBase}
          autoCorrect={false} autoCapitalize="none" maxLength={1024} placeholder="https://api.example.com/v1" />}
        <Field label="Connection name" value={label} onChangeText={setLabel} maxLength={48} placeholder="Personal" />
        {!anonymous && <Field label="API key or access token" secureTextEntry autoCorrect={false} autoCapitalize="none" maxLength={4096}
          value={secret} onChangeText={setSecret} hint="Encrypted on your Boots server. Use a server you trust. Your provider receives chat context and tool results." />}
        {provider !== 'sonar' && <Card>
          <Toggle label="Use Boots tools" value={tools} onChange={setTools} disabled={busy}
            hint="Turn off for models without function calling." />
        </Card>}
        <Button label={anonymous ? 'Connect' : 'Save key'} busy={busy} disabled={!label.trim() || (!anonymous && secret.trim().length < 12) ||
          (current.custom && !base.trim().startsWith('https://'))} onPress={add} />
      </>}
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
