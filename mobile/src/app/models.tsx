import { router, useFocusEffect, useLocalSearchParams } from 'expo-router';
import { useCallback, useEffect, useState } from 'react';
import {
  needsProvider, acceptsModelId, canSaveModelKey, keyProvider, matchingModels, matchingProviders, providerName,
  providerSubtitle, routeName, validModelId, type ApiProvider, type ChatRoute, type ModelKey, type Providers,
} from '../lib/models';
import { useSelection } from '../lib/selection';
import { message, useApi, useResource } from '../lib/session';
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
      {providers.error ? <>
        <Notice error>{providers.error}</Notice>
        <Button label="Try again" busy={providers.refreshing} onPress={providers.refresh} />
      </> : !data ? <Loading /> : bot
        ? <Picker id={bot} info={data} reload={providers.reload} />
        : <Settings info={data} reload={providers.reload} />}
    </Screen>
  );
}

function Picker({ id, info, reload }: Connections & { id: string }) {
  const api = useApi();
  const ui = useUi();
  const theme = useTheme();
  const bots = useResource('bots', api.bots, ['bots']);
  const bot = bots.data?.find((b) => b.id === id);
  const own = !!bot?.owned && !bot.shared;
  const { route, select } = useSelection(id, own);
  const [expanded, setExpanded] = useState<string | null>(
    route?.source === 'personal' ? route.key_id : route?.source === 'server' ? 'server' : null,
  );
  // The create endpoint returns 204. Resolve the new ID from the refreshed
  // account list, which can arrive via either the live event or reload.
  const [added, setAdded] = useState<{ provider: string; label: string }>();
  useEffect(() => {
    if (!added) return;
    const key = info.keys.find((k) => k.label === added.label && k.provider === added.provider);
    if (key) {
      setExpanded(key.id);
      setAdded(undefined);
    }
  }, [added, info.keys]);
  const choose = async (choice?: ChatRoute) => {
    if (await ui.attempt(() => select(choice))) router.back();
  };
  const check = <Icon name="check" color={theme.accent} />;
  return (
    <>
      {(needsProvider(route, info) || (route?.source === 'personal' && !own)) ? (
        <Notice>{own ? 'Add a provider or choose a model below to start chatting.' : 'Choose an available model for this shared chat.'}</Notice>
      ) : route && <Card><Row title="Current choice" subtitle={routeName(route, info)} lines={3} /></Card>}
      <Heading>Model providers</Heading>
      <Card>
        {info.server && <Row title="Boots server" subtitle="Use the bot’s default model" onPress={() => choose()} right={!route ? check : null} />}
        {info.server && <Row title="Server OpenRouter"
          subtitle={info.allowed_models.length ? `${info.allowed_models.length} allowed` : 'All models'}
          onPress={() => setExpanded(expanded === 'server' ? null : 'server')}
          right={<Icon name={expanded === 'server' ? 'down' : 'next'} />} />}
        {own && info.keys.map((key) => (
          <Row key={key.id} title={key.label} subtitle={keyProvider(info, key) === key.label ? undefined : keyProvider(info, key)} onPress={() => setExpanded(expanded === key.id ? null : key.id)}
            right={<Icon name={expanded === key.id ? 'down' : 'next'} />} />
        ))}
        <Row title="Provider settings" onPress={() => router.push('/models')} />
      </Card>
      {own && <AddProvider info={info} reload={reload} open={expanded === 'add'} setOpen={(open) => setExpanded(open ? 'add' : null)}
        onConnected={(provider, label) => setAdded({ provider, label })} />}
      {expanded === 'server' && info.server && (
        <Catalog key="server" title="Server OpenRouter" ids={info.allowed_models} full={false}
          selected={route?.source === 'server' ? [route.model] : []}
          pick={(model) => choose({ source: 'server', model })} />
      )}
      {own && info.keys.filter((k) => k.id === expanded).map((key) => (
        <Catalog key={key.id} title={keyProvider(info, key) === key.label ? key.label : `${keyProvider(info, key)} · ${key.label}`} full account={key}
          selected={route?.source === 'personal' && route.key_id === key.id ? [route.model] : []}
          pick={(model) => choose({ source: 'personal', key_id: key.id, model })} />
      ))}
      {bot && (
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
        ? <Notice error={!!catalog.error}>No catalog. Check the key or enter a model ID above.</Notice>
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

type Connections = { info: Providers; reload: () => Promise<void> };

function AddProvider({ info, reload, open, setOpen, onConnected }: Connections & {
  open: boolean;
  setOpen: (open: boolean) => void;
  onConnected?: (provider: string, label: string) => void;
}) {
  const [search, setSearch] = useState('');
  const [provider, setProvider] = useState('');
  const current = open ? info.api?.find((item) => item.id === provider) : undefined;
  const [busy, setBusy] = useState(false);
  const ui = useUi();
  const theme = useTheme();
  const reset = () => { setProvider(''); setSearch(''); };
  if (!info.api?.length) return <Notice error>Update your Boots server to add personal providers.</Notice>;
  const matches = matchingProviders(info.api, search);
  return (
    <>
      <Card>
        <Row title={open ? 'Cancel' : 'Add provider'} left={!open ? <Icon name="plus" color={theme.accent} /> : null}
          right={<Icon name={open ? 'down' : 'next'} />} onPress={busy ? undefined : () => {
            reset();
            setOpen(!open);
          }} />
      </Card>
      {open && (current ? (
        <>
          <Card>
            <Row title={current.name} subtitle="Change provider" right={<Icon name="next" />} onPress={busy ? undefined : reset} />
          </Card>
          <ConnectionFields key={current.id} provider={current} keys={info.keys} busy={busy} setBusy={setBusy}
            onSaved={async (label) => {
              await reload();
              setOpen(false);
              onConnected?.(current.id, label);
              reset();
              ui.toast('Provider connected');
            }} />
        </>
      ) : (
        <>
          <SearchField label="Search providers" value={search} onChangeText={setSearch} />
          {matches.length ? (
            <Card>
              {matches.map((p) => <Row key={p.id} title={p.name} subtitle={providerSubtitle(p.id)}
                right={<Icon name="next" />} onPress={() => setProvider(p.id)} />)}
            </Card>
          ) : <Notice>No matching providers. For Claude Code, Codex or Antigravity, enable Use on my phone in Boots on your computer.</Notice>}
        </>
      ))}
    </>
  );
}

function ConnectionFields({ provider, keys, busy, setBusy, onSaved }: {
  keys: ModelKey[];
  provider: ApiProvider; busy: boolean; setBusy: (busy: boolean) => void; onSaved: (label: string) => Promise<void>;
}) {
  const api = useApi();
  const anonymous = provider.id === 'kilo-free';
  const [label, setLabel] = useState(() => {
    let name = provider.name;
    for (let n = 2; keys.some((k) => k.label === name); n++) name = provider.name + ' ' + n;
    return name;
  });
  const [secret, setSecret] = useState('');
  const [base, setBase] = useState('');
  const [tools, setTools] = useState(provider.id !== 'sonar' && !anonymous);
  const [error, setError] = useState('');
  useFocusEffect(useCallback(() => () => { setSecret(''); setBase(''); }, []));
  const add = async () => {
    setBusy(true);
    setError('');
    const key = anonymous ? '' : secret.trim();
    setSecret('');
    try {
      await api.connectProvider(provider.id, label.trim(), key, tools, provider.custom ? base.trim() : undefined);
      await onSaved(label.trim());
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  if (!anonymous && !canSaveModelKey(api.credentials.server)) {
    return <Notice error>Save keys over HTTPS or on the computer running your Boots server. You can still select saved connections or use Kilo Free.</Notice>;
  }
  return (
    <>
      <Notice>{provider.hint}</Notice>
      {provider.custom && <Field label="HTTPS base URL" value={base} onChangeText={setBase}
        autoCorrect={false} autoCapitalize="none" maxLength={1024} placeholder="https://api.example.com/v1" />}
      <Field label="Connection name" value={label} onChangeText={setLabel} maxLength={48} placeholder="Personal" />
      {!anonymous && <Field label="API key or access token" secureTextEntry autoCorrect={false} autoCapitalize="none" maxLength={4096}
        value={secret} onChangeText={setSecret} hint="Encrypted on your Boots server. Use a server you trust. Your provider receives chat context and tool results." />}
      {provider.id !== 'sonar' && <Card>
        <Toggle label="Use Boots tools" value={tools} onChange={setTools} disabled={busy}
          hint="Turn off for models without function calling." />
      </Card>}
      {!!error && <Notice error>{error}</Notice>}
      <Button label={anonymous ? 'Connect' : 'Save key'} busy={busy} disabled={!label.trim() || (!anonymous && secret.trim().length < 12) ||
        (provider.custom && !base.trim().startsWith('https://'))} onPress={add} />
    </>
  );
}

function Settings({ info, reload }: Connections) {
  const api = useApi();
  const ui = useUi();
  const theme = useTheme();
  const [adding, setAdding] = useState(false);
  const members = useResource('members', api.members, ['members']);
  const admin = members.data?.some((m) => m.me && m.admin);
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
          <Row key={key.id} title={key.label} subtitle={keyProvider(info, key) === key.label ? undefined : keyProvider(info, key)} right={<Icon name="trash" color={theme.red} />}
            onPress={busy ? undefined : () => ui.confirm(`Remove “${key.label}” from Boots?`, 'Remove', () => save(() => api.removeModelKey(key.id)))} />
        ))}
      </Card>}
      <AddProvider info={info} reload={reload} open={adding} setOpen={setAdding} />
      <Heading>Connected computers</Heading>
      <Card>
        <Row title={info.desktop.map(providerName).join(', ') || 'No computer connected'} lines={4}
          subtitle="On your computer, enable Use on my phone in Settings → Models. In a chat, tap + and choose Models." />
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
