export type DesktopProvider = 'Codex' | 'Claude' | 'Antigravity';
export type Providers = {
  server: boolean;
  allowed_models: string[];
  keys: { id: string; label: string }[];
  desktop: DesktopProvider[];
};

export type ChatRoute =
  | { source: 'server'; model: string }
  | { source: 'personal'; model: string; key_id: string }
  | { source: 'desktop'; provider: DesktopProvider };

export function providerName(name: DesktopProvider) {
  return name === 'Claude' ? 'Claude Code' : name;
}

export function routeName(route?: ChatRoute, info?: Providers) {
  if (!route) return 'Boots server · Default';
  if (route.source === 'desktop') {
    const offline = info && !info.desktop.includes(route.provider);
    return providerName(route.provider) + (offline ? ' · Computer offline' : ' · Computer');
  }
  if (route.source === 'server') return 'Server · ' + route.model;
  const key = info?.keys.find((k) => k.id === route.key_id);
  return 'Personal · ' + (key ? key.label + ' · ' : '') + route.model;
}

export function matchingModels(ids: string[], query: string) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return ids.filter((id) => words.every((word) => id.toLowerCase().includes(word)));
}

export function routeError(route: ChatRoute, status: number): string | undefined {
  if (route.source === 'desktop') {
    if (status === 503) return 'Your computer is offline or busy. Check Boots on your computer or choose another model.';
    if (status === 422 && route.provider === 'Antigravity') return 'Antigravity supports text only. Remove photos or choose another model.';
  }
  if (status === 404 || status === 403 || status === 503) return 'This choice is unavailable. Open Models and choose another provider.';
}
