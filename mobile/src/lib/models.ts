export type DesktopProvider = 'Codex' | 'Claude' | 'Antigravity' | 'Copilot' | 'OpenCode' | 'Ollama' | 'LmStudio';
export type ApiProvider = { id: string; name: string; hint: string; custom: boolean };
export type ModelKey = { id: string; label: string; provider?: string };

export type Providers = {
  api?: ApiProvider[];
  server: boolean;
  allowed_models: string[];
  keys: ModelKey[];
  desktop: DesktopProvider[];
};

export type ChatRoute =
  | { source: 'server'; model: string }
  | { source: 'personal'; model: string; key_id: string }
  | { source: 'desktop'; provider: DesktopProvider };

export function providerName(name: DesktopProvider) {
  const names: Partial<Record<DesktopProvider, string>> = {
    Claude: 'Claude Code', LmStudio: 'LM Studio', Copilot: 'GitHub Copilot', OpenCode: 'OpenCode CLI',
  };
  return names[name] ?? name;
}

export function keyProvider(info: Providers, key: ModelKey) {
  return info.api?.find((p) => p.id === key.provider)?.name ??
    (!key.provider || key.provider === 'openrouter' ? 'OpenRouter' : 'Unknown provider');
}

export function canSaveModelKey(server: string) {
  try {
    const url = new URL(server);
    return !url.username && !url.password && !url.search && !url.hash &&
      (url.protocol === 'https:' ||
        (url.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname)));
  } catch {
    return false;
  }
}

export function acceptsModelId(provider?: string) {
  return !!provider && !['openrouter', 'opencode', 'opencode-go', 'commandcode', 'cline-pass', 'kilo-free'].includes(provider);
}

export function validModelId(id: string) {
  return /^[a-zA-Z0-9_./:~-]{1,200}$/.test(id);
}

export function storedChoice(explicit: string | null, last: string | null): ChatRoute | undefined {
  return JSON.parse(explicit ?? last ?? 'null') ?? undefined;
}

export function needsProvider(route?: ChatRoute, info?: Providers) {
  if (!route || route.source === 'server') return !info?.server;
  if (route.source === 'personal' && info) return !info.keys.some((k) => k.id === route.key_id);
  return false;
}

export function routeName(route?: ChatRoute, info?: Providers) {
  if (info && needsProvider(route, info)) return 'Choose a provider';
  if (!route) return 'Boots server · Default';
  if (route.source === 'desktop') {
    const offline = info && !info.desktop.includes(route.provider);
    return providerName(route.provider) + (offline ? ' · Computer offline' : ' · Computer');
  }
  if (route.source === 'server') return 'Server · ' + route.model;
  const key = info?.keys.find((k) => k.id === route.key_id);
  if (info && key?.provider) return keyProvider(info, key) + ' · ' + key.label + ' · ' + route.model;
  return 'Personal · ' + (key ? key.label + ' · ' : '') + route.model;
}

export function matchingModels(ids: string[], query: string) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return ids.filter((id) => words.every((word) => id.toLowerCase().includes(word)));
}

const suggested = ['openrouter', 'openai', 'anthropic', 'gemini', 'kilo-free', 'opencode-go', 'deepseek'];

export function providerSubtitle(id: string) {
  if (id === 'anthropic') return 'Claude API';
  if (id === 'kilo-free') return 'No key needed';
  if (id === 'openai') return 'GPT API';
  return undefined;
}

/** The server decides which connections exist. Desktop logins are a separate route. */
export function matchingProviders(providers: ApiProvider[], query: string) {
  const rank = (id: string) => {
    const index = suggested.indexOf(id);
    return index < 0 ? suggested.length : index;
  };
  return providers
    .filter((p) => matchingModels([`${p.name} ${p.id} ${providerSubtitle(p.id) ?? ''}`], query).length)
    .sort((a, b) => rank(a.id) - rank(b.id));
}

export function routeError(route: ChatRoute | undefined, status: number): string | undefined {
  if (!route || route.source === 'server') {
    if (status === 503) return 'Server chat is unavailable. Open Models and add or select a provider.';
    if (!route) return;
  }
  if (route.source === 'desktop') {
    if (status === 503) return 'Your computer is offline or busy. Check Boots on your computer or choose another model.';
    if (status === 422 && route.provider === 'Antigravity') return 'Antigravity supports text only. Remove photos or choose another model.';
  }
  if (route.source === 'personal' && status === 422) return 'This provider cannot use that model. Open Models to refresh the list.';
  if (status === 404 || status === 403 || status === 503) return 'This choice is unavailable. Open Models and choose another provider.';
}
