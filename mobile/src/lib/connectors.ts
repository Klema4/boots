import type { Catalog, CatalogEntry, Connector, McpPreset } from './types';

/** One service that can be connected. */
export type Service = {
  id: string;
  name: string;
  category: string;
  description: string;
  color: string;
  /** Tells apart two ways to connect one service. */
  mcp: boolean;
  /** Lower case without accents, for searching. */
  text: string;
  app: CatalogEntry | null;
  preset: McpPreset | null;
};

export const CUSTOM = 'custom';
const custom: McpPreset = {
  id: '', name: 'Custom MCP server', category: 'Developer Tools', accent_hex: '#ff9310',
  description: 'Any remote MCP server that you have the address of.',
  url: '', url_template: true, auth_mode: 'optional_bearer',
  token_label: 'Token', token_placeholder: '', setup_hint: '',
};

export const plain = (text: string) => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();

function service(app: CatalogEntry | null, preset: McpPreset | null): Service {
  const entry = (app ?? preset)!;
  const name = entry.id ? entry.name.replace(/ MCP$/, '') : entry.name;
  return {
    id: entry.id || CUSTOM, name, category: entry.category, description: entry.description,
    color: entry.accent_hex, mcp: !!preset, app, preset,
    text: plain([entry.name, entry.category, entry.description, ...(entry.tags ?? [])].join(' ')),
  };
}

let last: { catalog: Catalog; services: Service[] } | undefined;

/** The whole catalog by name. The result is kept, because several screens need it. */
export function services(catalog: Catalog | undefined): Service[] {
  if (!catalog) return [];
  if (last?.catalog !== catalog) {
    last = {
      catalog,
      services: [
        ...catalog.providers.filter((p) => p.id !== 'mcp').map((p) => service(p, null)),
        ...[custom, ...catalog.mcp_presets].map((p) => service(null, p)),
      ].sort((a, b) => plain(a.name).localeCompare(plain(b.name)) || Number(a.mcp) - Number(b.mcp)),
    };
  }
  return last.services;
}

export function search(all: Service[], query: string, category: string | null) {
  const words = plain(query).split(/\s+/).filter(Boolean);
  const found = all.filter((s) => (!category || s.category === category) && words.every((word) => s.text.includes(word)));
  if (!words.length) return found;
  // A match in the name comes before one in the description.
  const rank = (s: Service) => {
    const name = plain(s.name);
    return name.startsWith(words[0]) ? 0 : name.includes(words[0]) ? 1 : 2;
  };
  return found.sort((a, b) => rank(a) - rank(b));
}

/** The catalog id of a connector that was added. */
export const serviceId = (c: Connector) => c.mcp_preset_id || c.provider;

const POPULAR = [
  'gmail', 'google_calendar', 'google_drive', 'notion', 'slack', 'github', 'todoist', 'spotify',
  'outlook', 'linear', 'home_assistant', 'discord', 'trello', 'dropbox', 'youtube', 'figma',
];

/** Well known services that are not connected yet. */
export function popular(all: Service[], connected: Connector[], count: number) {
  const used = new Set(connected.map(serviceId));
  return POPULAR.filter((id) => !used.has(id) && !used.has(`mcp_${id}`))
    .flatMap((id) => all.find((s) => s.id === id) ?? [])
    .slice(0, count);
}

export type Status = { label: string; tone: 'ok' | 'off' | 'error' };

export function status(c: Connector): Status {
  if (!c.enabled) return { label: 'Turned off', tone: 'off' };
  if (c.last_error || c.status !== 'connected') return { label: 'Needs attention', tone: 'error' };
  return { label: 'Connected', tone: 'ok' };
}
