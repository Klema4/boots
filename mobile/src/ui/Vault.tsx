import { useEffect, useRef, useState } from 'react';
import { Alert, AppState, Modal, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { message, useApi } from '../lib/session';
import { useTheme } from '../lib/theme';
import { vaultRequest, type VaultItem, type VaultList } from '../lib/vault';
import { Icon } from './icons';
import { Button, Card, Field, IconButton, Loading, Notice, Row, Screen, SearchField, Segments, T, Toggle } from './kit';

type Request = { title?: string; password?: boolean };
const blank = ({ title = '', password }: Request): VaultItem => {
  const name = title.toUpperCase().replace(/[^A-Z0-9]+/g, '_').replace(/^_+|_+$/g, '').slice(0, 64);
  return {
    auth: password ? 'basic' : 'bearer',
    name: title && !/^[A-Z]/.test(name) ? (password ? 'PASSWORD' : 'API_KEY') : name,
    label: title, username: '', hint: '', endpoint: '',
  };
};

export function Vault({ bot, request, close }: { bot: string; request: Request; close: (resume?: boolean) => void }) {
  const api = useApi();
  const theme = useTheme();
  const insets = useSafeAreaInsets();
  const [list, setList] = useState<VaultList>();
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [search, setSearch] = useState('');
  const [tab, setTab] = useState(0);
  const [selected, select] = useState<VaultItem>();
  const [draft, setDraft] = useState<VaultItem | undefined>(() => request.title ? blank(request) : undefined);
  const [value, setValue] = useState('');
  const [visible, reveal] = useState(false);
  const [access, allow] = useState(false);
  const [expanded, expand] = useState(!request.title);

  // The active chat may change while a save is in flight.
  const currentClose = useRef<typeof close | null>(null);
  useEffect(() => {
    currentClose.current = close;
    return () => { currentClose.current = null; };
  }, [close]);

  useEffect(() => {
    let current = true;
    vaultRequest(api, bot).then((data) => current && setList(data), (e) => current && setError(message(e)));
    const listener = AppState.addEventListener('change', (state) => { if (state !== 'active') reveal(false); });
    return () => { current = false; listener.remove(); };
  }, [api, bot]);

  function edit(item?: VaultItem) {
    setValue('');
    reveal(false);
    allow(!!item?.endpoint);
    setDraft(item);
    setError('');
  }
  function back() {
    if (busy) return;
    if (request.title || (!selected && !draft)) close();
    else if (draft) edit();
    else select(undefined);
  }
  async function change(remove = false) {
    if (!list || busy) return;
    const operation = remove && selected ? { remove: selected.name, revision: list.revision }
      : draft ? { item: { ...draft, endpoint: access ? draft.endpoint.trim() : '' }, original: selected?.name, revision: list.revision, value }
      : undefined;
    if (!operation) return;
    reveal(false);
    setBusy(true);
    try {
      setList(await vaultRequest(api, bot, operation));
      edit();
      select(undefined);
      setTab(0);
      setSearch('');
      if (request.title) currentClose.current?.(access);
    } catch (e) {
      expand(true);
      setError(message(e));
    } finally {
      setBusy(false);
    }
  }
  const items = list?.items ?? [];
  const passwords = items.filter((i) => i.auth === 'basic').length;
  const rows = items.filter((i) => (!tab || (tab === 1) === (i.auth === 'basic')) &&
    [i.name, i.label, i.hint].some((s) => s.toLowerCase().includes(search.trim().toLowerCase())));
  const basic = draft?.auth === 'basic';
  const title = request.title || (draft ? (selected ? 'Edit item' : basic ? 'Add password' : 'Add API key') : selected?.name || 'Vault');
  return (
    <Modal animationType="slide" onRequestClose={back}>
      <View style={{ flex: 1, paddingTop: insets.top, backgroundColor: theme.bg }}>
        <Screen title={title} back={false} right={<IconButton icon="close" label="Close" onPress={back} />}>
          {!!error && <Notice error>{error}</Notice>}
          {!list ? !error && <Loading /> : draft ? (
            <>
              {expanded && <>
                <Field label="Variable name" value={draft.name} autoCorrect={false} autoCapitalize="characters" maxLength={64}
                  onChangeText={(name) => setDraft({ ...draft, name })} hint="Uppercase letters, digits and underscores" />
                <Field label="Label (optional)" value={draft.label} maxLength={100} onChangeText={(label) => setDraft({ ...draft, label })} />
              </>}
              <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                <View style={{ flex: 1 }}>
                  <Field label={basic ? 'Password' : 'API key'} value={value} onChangeText={setValue}
                    autoCapitalize="none" autoCorrect={false} secureTextEntry={!visible} autoComplete="off"
                    textContentType="none" placeholder={selected ? '••••••••••••' : ''}
                    hint={selected ? 'Leave blank to keep the saved value.' : undefined} />
                </View>
                <IconButton icon={visible ? 'hide' : 'show'} label={visible ? 'Hide' : 'Show'} onPress={() => reveal(!visible)} />
              </View>
              {basic && (expanded || access) && (
                <Field label={access ? 'Username for HTTP Basic' : 'Username (optional)'} autoCapitalize="none" autoCorrect={false}
                  value={draft.username} onChangeText={(username) => setDraft({ ...draft, username })} />
              )}
              {expanded ? (
                <Field label="Hint for the bot (optional)" value={draft.hint} maxLength={300} onChangeText={(hint) => setDraft({ ...draft, hint })} />
              ) : <Button kind="plain" label={`${draft.name} · Edit details`} onPress={() => expand(true)} />}
              <Toggle label="Allow bot access" value={access} onChange={allow}
                hint={access ? 'Boots sends the credential to this exact URL and shares the JSON response, label and hint with the model.' : 'Stored in Vault only.'} />
              {access && <>
                <Field label="Trusted HTTPS URL (GET)" value={draft.endpoint} placeholder="https://api.example.com/account"
                  autoCapitalize="none" autoCorrect={false} keyboardType="url" onChangeText={(endpoint) => setDraft({ ...draft, endpoint })} />
                {!basic && <Segments options={['Bearer token', 'X-API-Key']} selected={draft.auth === 'bearer' ? 0 : 1}
                    onSelect={(i) => setDraft({ ...draft, auth: i ? 'api_key' : 'bearer' })} />}
              </>}
              <Button label={request.title && access ? 'Save & continue' : 'Save to Vault'} busy={busy} onPress={() => change()}
                disabled={!/^[A-Z_][A-Z_0-9]{0,63}$/.test(draft.name) || (!selected && !value) ||
                  (access && (!draft.endpoint.trim() || (basic && !draft.username.trim())))} />
              <Button label="Cancel" kind="plain" onPress={back} />
            </>
          ) : selected ? (
            <>
              <Card>
                <Row title="Variable" subtitle={selected.name} />
                <Row title="Value" subtitle="••••••••••••" />
                {!!selected.label && <Row title="Label" subtitle={selected.label} />}
                {!!selected.username && <Row title="Username" subtitle={selected.username} />}
                {!!selected.hint && <Row title="Hint" subtitle={selected.hint} lines={6} />}
                <Row title="Bot access" subtitle={selected.endpoint || 'Off'} lines={5} />
              </Card>
              <Button label="Edit" onPress={() => edit(selected)} disabled={busy} />
              <Button label="Remove" kind="danger" busy={busy} onPress={() => Alert.alert('Remove permanently?', selected.name, [
                { text: 'Cancel', style: 'cancel' }, { text: 'Remove', style: 'destructive', onPress: () => change(true) },
              ])} />
            </>
          ) : (
            <>
              <SearchField value={search} onChangeText={setSearch} label="Search Vault" />
              <Segments options={[`All ${items.length}`, `Passwords ${passwords}`, `API keys ${items.length - passwords}`]} selected={tab} onSelect={setTab} />
              <Button label="Add item" icon="plus" onPress={() => Alert.alert('Add item', undefined, [
                { text: 'Password', onPress: () => edit(blank({ password: true })) },
                { text: 'API key', onPress: () => edit(blank({})) }, { text: 'Cancel', style: 'cancel' },
              ])} />
              {rows.length ? <Card>{rows.map((item) => (
                <Row key={item.name} title={item.label || item.name} subtitle={item.label ? item.name : undefined}
                  left={<Icon name="vault" />} tag={item.endpoint ? 'Bot access' : undefined} onPress={() => select(item)} />
              ))}</Card> : <Notice>{items.length ? 'No matching items.' : 'Add a password or API key to get started.'}</Notice>}
              <T size="small" color={theme.secondary}>Encrypted on your server with ML-KEM-768 and AES-256-GCM</T>
            </>
          )}
        </Screen>
      </View>
    </Modal>
  );
}
