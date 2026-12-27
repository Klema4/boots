import { fetch as streamingFetch } from 'expo/fetch';
import { canSaveModelKey, routeError, type Providers, type ChatRoute } from './models';
import { LineReader } from './protocol';
import type {
  Bot, Catalog, Computer, Connector, Desktop, Discord, Member, Memory, MessagePage, Picture,
  Routine, RoutineRun, Session, SignIn, StreamEvent,
} from './types';

export type Credentials = { server: string; token: string; principal: string; code: string };

export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

const REASONS: Record<number, string> = {
  401: 'This device is no longer signed in. Connect it again with a new code.',
  403: 'You do not have access to this.',
  404: 'Not found. It may have been deleted.',
  409: 'It changed or is busy right now. Try again.',
  413: 'The image is too large.',
  429: 'Too many requests. Try again in a moment.',
};

async function explain(response: Response | Awaited<ReturnType<typeof streamingFetch>>, fallback?: string) {
  let detail = '';
  try {
    const body = JSON.parse(await response.text());
    if (typeof body?.error === 'string') detail = body.error;
  } catch {}
  return new ApiError(
    response.status,
    detail || fallback || REASONS[response.status] || `The server returned an error (${response.status}).`,
  );
}

async function send(url: string, init: RequestInit, timeout: number): Promise<Response> {
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), timeout);
  try {
    return await fetch(url, { ...init, signal: abort.signal });
  } catch {
    throw new ApiError(0, 'Cannot reach the server. Check that it is running and on the same network.');
  } finally {
    clearTimeout(timer);
  }
}

/** The server issues a one-time code for a new account after checking registration. */
export async function register(server: string, password: string): Promise<Credentials> {
  const response = await send(
    `${server}/v1/pairing/request`,
    {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ password }),
    },
    15_000,
  );
  if (!response.ok) {
    const hint = response.status === 403 ? 'Ask an admin for an invitation or check the server password.' : undefined;
    throw await explain(response, hint);
  }
  const { code } = await response.json();
  return pair(server, code);
}

/** Exchanges a one-time code for this device's token. */
export async function pair(server: string, code: string): Promise<Credentials> {
  const response = await send(
    `${server}/v1/pairing/complete`,
    {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ code: code.trim() }),
    },
    15_000,
  );
  if (response.status === 401) {
    throw new ApiError(401, 'This code is invalid, expired or already used. Request a new code.');
  }
  if (!response.ok) throw await explain(response);
  const { device_token, principal_id } = await response.json();
  return { server, token: device_token, principal: principal_id, code: code.trim() };
}

export type NewConnector = {
  provider: string;
  label?: string;
  access_token?: string;
  secondary_secret?: string;
  base_url?: string;
  username?: string;
  mcp_url?: string;
  mcp_auth_header?: string;
  mcp_preset_id?: string;
  bearer_token?: string;
  allow_write: boolean;
};

export class Api {
  constructor(readonly credentials: Credentials) {}

  get headers() {
    return { Authorization: `Bearer ${this.credentials.token}` };
  }

  private async call<T>(method: string, path: string, body?: unknown, timeout = 30_000): Promise<T> {
    const response = await send(
      `${this.credentials.server}/v1/${path}`,
      {
        method,
        headers: body === undefined ? this.headers : { ...this.headers, 'Content-Type': 'application/json' },
        body: body === undefined ? undefined : JSON.stringify(body),
      },
      timeout,
    );
    if (!response.ok) throw await explain(response);
    const text = await response.text();
    return (text ? JSON.parse(text) : null) as T;
  }

  bots = () => this.call<Bot[]>('GET', 'bots');
  createBot = (bot: Partial<Bot>) => this.call<Bot>('POST', 'bots', bot);
  updateBot = (id: string, bot: Partial<Bot>) => this.call<Bot>('PATCH', `bots/${id}`, bot);
  archiveBot = (id: string) => this.call<null>('DELETE', `bots/${id}`);
  setAccess = (bot: string, member: string, enabled: boolean) =>
    this.call<null>('PUT', `bots/${bot}/access`, { member, enabled });

  sessions = (bot: string) => this.call<Session[]>('GET', `sessions?bot_id=${bot}`);
  createSession = (bot_id: string) =>
    this.call<{ session_id: string; continuation_token: string }>('POST', 'sessions', { bot_id });
  deleteSession = (id: string) => this.call<null>('DELETE', `sessions/${id}`);
  messages = (session: string, limit: number, before?: number) =>
    this.call<MessagePage>(
      'GET',
      `sessions/${session}/messages?limit=${limit}${before === undefined ? '' : `&before=${before}`}`,
    );
  react = (session: string, seq: number, emoji: string) =>
    this.call<{ reactions: string[]; added?: boolean }>('POST', `sessions/${session}/messages/${seq}/react`, { emoji });
  stop = (session: string) => this.call<null>('POST', `sessions/${session}/stop`);

  /** Yields batches of events as they arrive. */
  async *reply(
    session: string,
    body: { continuation_token: string; message: string; images: Picture[]; route?: ChatRoute; reaction_to?: [number, string] },
    signal: AbortSignal,
  ): AsyncGenerator<StreamEvent[]> {
    const timezone = Intl.DateTimeFormat().resolvedOptions().timeZone;
    const response = await streamingFetch(
      `${this.credentials.server}/v1/sessions/${session}/${body.route ? 'routed' : 'messages'}`,
      {
        method: 'POST',
        headers: { ...this.headers, 'Content-Type': 'application/json' },
        body: JSON.stringify({ ...body, timezone }),
        signal,
      },
    );
    if (!response.ok) throw await explain(response, body.route && routeError(body.route, response.status));
    const reader = response.body!.getReader();
    const lines = new LineReader();
    while (true) {
      const { done, value } = await reader.read();
      const events = done ? lines.end() : lines.push(value);
      if (events.length) yield events;
      if (done) return;
    }
  }

  routines = () => this.call<Routine[]>('GET', 'routines');
  routineRuns = (id: string) => this.call<RoutineRun[]>('GET', `routines/${id}/runs`);
  controlRoutine = (id: string, action: 'pause' | 'resume' | 'run' | 'delete') =>
    this.call<null>('POST', `routines/${id}/${action}`);

  memories = (bot: string) => this.call<Memory[]>('GET', `memories?bot_id=${bot}`);
  addMemory = (bot_id: string, content: string) =>
    this.call<Memory>('POST', 'memories', { bot_id, content });
  deleteMemory = (id: string) => this.call<null>('DELETE', `memories/${id}`);

  members = () => this.call<Member[]>('GET', 'members');
  setRegistration = (enabled: boolean) => this.call<null>('PUT', 'settings/registration', { public: enabled });
  invite = (device: boolean) => this.call<{ code: string }>('POST', 'invitations', { device });
  saveProfile = (name: string, avatar: string) => this.call<null>('PUT', 'members', { name, avatar });
  instructions = () => this.call<string>('GET', 'settings/instructions');
  saveInstructions = (text: string) => this.call<null>('PUT', 'settings/instructions', text);
  providers = () => this.call<Providers>('GET', 'models/providers?multi=true').catch((error) => {
    if (error instanceof ApiError && error.status === 404) {
      throw new ApiError(404, 'Personal providers need Boots server 0.2.0 or later. Update the server, then retry.');
    }
    throw error;
  });
  keyModels = (id: string) => this.call<string[]>('GET', `models/keys/${encodeURIComponent(id)}/models`);
  connectProvider = async (provider: string, label: string, key: string, tools: boolean, base?: string) => {
    const { server } = this.credentials;
    if (!canSaveModelKey(server) && (provider !== 'kilo-free' || key || base)) {
      throw new ApiError(0, 'Save keys over HTTPS or on the computer running your Boots server.');
    }
    const abort = new AbortController();
    const timer = setTimeout(() => abort.abort(), 15_000);
    try {
      const response = await streamingFetch(`${server}/v1/models/connections`, {
        method: 'POST', redirect: 'error', signal: abort.signal,
        headers: { ...this.headers, 'Content-Type': 'application/json' },
        body: JSON.stringify({ provider, label, key, tools, base }),
      });
      if (!response.ok) throw new ApiError(response.status, response.status === 409
        ? 'That connection name is already in use.' : 'Check the provider, endpoint, key and name.');
    } catch (error) {
      if (error instanceof ApiError) throw error;
      throw new ApiError(0, 'Could not save this connection. Check your Boots server.');
    } finally {
      clearTimeout(timer);
    }
  };
  removeModelKey = (id: string) => this.call<null>('DELETE', `models/keys/${encodeURIComponent(id)}`);
  allowModels = (ids: string[]) => this.call<null>('PUT', 'models/allowed', ids);
  allModels = () => this.call<string[]>('GET', 'models/catalog?full=true');
  models = () => this.call<string[]>('GET', 'models/catalog');

  catalog = () => this.call<Catalog>('GET', 'connectors/catalog');
  connectors = (bot?: string) =>
    this.call<Connector[]>('GET', bot ? `connectors?bot_id=${bot}` : 'connectors');
  addConnector = (body: NewConnector) => this.call<Connector>('POST', 'connectors', body, 60_000);
  updateConnector = (id: string, body: { enabled?: boolean; allow_write?: boolean }) =>
    this.call<Connector>('PATCH', `connectors/${id}`, body);
  deleteConnector = (id: string) => this.call<null>('DELETE', `connectors/${id}`);
  testConnector = (id: string) => this.call<Connector>('POST', `connectors/${id}/test`, {}, 60_000);
  setBotConnector = (bot: string, id: string, enabled: boolean) =>
    this.call<null>('PUT', `bots/${bot}/connectors/${id}`, { enabled });
  /** Nothing until the Discord connector is connected. */
  discord = () => this.call<Discord | null>('GET', 'discord');
  saveDiscord = (body: Partial<Discord>) =>
    this.call<Discord>('PUT', 'discord', { ...body, timezone: Intl.DateTimeFormat().resolvedOptions().timeZone }, 60_000);
  startSignIn = (
    provider: string,
    body: { mcp_url?: string; mcp_preset_id?: string; label?: string; allow_write: boolean },
  ) => this.call<SignIn>('POST', `connectors/${provider}/oauth/start`, body, 60_000);
  completeSignIn = (url: string) =>
    this.call<Connector>('POST', 'connectors/oauth/complete', { url }, 60_000);

  computer = (bot: string) => this.call<Computer>('GET', `bots/${bot}/computer`);
  wakeComputer = (bot: string) => this.call<Computer>('POST', `bots/${bot}/computer`, { action: 'wake' });
  stopComputer = (bot: string, generation: string) =>
    this.call<Computer>('POST', `bots/${bot}/computer`, { action: 'stop', generation });
  desktop = (bot: string, body: unknown) =>
    this.call<Desktop>('POST', `bots/${bot}/computer/desktop`, body, 5_000);
}
