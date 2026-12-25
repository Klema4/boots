import * as SecureStore from 'expo-secure-store';
import {
  createContext, useCallback, useContext, useEffect, useMemo, useRef, useState,
  type ReactNode,
} from 'react';
import { Api, ApiError, type Credentials } from './api';
import { Live } from './live';
import type { LiveEvent } from './types';

const KEY = 'boots.credentials';

type Session = {
  ready: boolean;
  api: Api | null;
  live: Live | null;
  signIn: (credentials: Credentials) => Promise<void>;
  signOut: () => Promise<void>;
};

const Context = createContext<Session | null>(null);

/** The last loaded data per screen, so returning to a screen shows it at once. */
const cache = new Map<string, unknown>();

export function SessionProvider({ children }: { children: ReactNode }) {
  const [ready, setReady] = useState(false);
  const [credentials, setCredentials] = useState<Credentials | null>(null);
  const [live, setLive] = useState<Live | null>(null);

  useEffect(() => {
    SecureStore.getItemAsync(KEY)
      .then((saved) => saved && setCredentials(JSON.parse(saved)))
      // A damaged or restored keystore only means pairing again.
      .catch(() => SecureStore.deleteItemAsync(KEY).catch(() => {}))
      .finally(() => setReady(true));
  }, []);

  useEffect(() => {
    if (!credentials) return;
    const socket = new Live(credentials);
    setLive(socket);
    return () => {
      socket.close();
      setLive(null);
    };
  }, [credentials]);

  const signIn = useCallback(async (next: Credentials) => {
    await SecureStore.setItemAsync(KEY, JSON.stringify(next));
    cache.clear();
    setCredentials(next);
  }, []);
  const signOut = useCallback(async () => {
    await SecureStore.deleteItemAsync(KEY);
    cache.clear();
    setCredentials(null);
  }, []);

  const api = useMemo(() => credentials && new Api(credentials), [credentials]);
  const value = useMemo(
    () => ({ ready, api, live, signIn, signOut }),
    [ready, api, live, signIn, signOut],
  );
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

export function useSession() {
  const session = useContext(Context);
  if (!session) throw new Error('Missing SessionProvider');
  return session;
}

/** For screens that are only reachable when signed in. */
export function useApi(): Api {
  const { api } = useSession();
  // Screens stay mounted for a moment while signing out.
  const last = useRef(api);
  if (api) last.current = api;
  if (!last.current) throw new Error('Not signed in');
  return last.current;
}

export function useLive(listener: (event: LiveEvent) => void) {
  const { live } = useSession();
  const latest = useRef(listener);
  latest.current = listener;
  useEffect(() => live?.on((event) => latest.current(event)), [live]);
}

export function message(error: unknown) {
  return error instanceof Error ? error.message : 'Something went wrong.';
}

/** Loads data and reloads it when the server reports one of the given changes. */
export function useResource<T>(key: string, load: () => Promise<T>, on: LiveEvent['type'][] = []) {
  const { signOut } = useSession();
  const [data, setData] = useState<T | undefined>(() => cache.get(key) as T | undefined);
  const [error, setError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const loader = useRef(load);
  loader.current = load;
  const request = useRef(0);

  const reload = useCallback(async () => {
    const id = ++request.current;
    try {
      const next = await loader.current();
      if (id !== request.current) return;
      cache.set(key, next);
      setData(next);
      setError(null);
    } catch (e) {
      if (id !== request.current) return;
      if (e instanceof ApiError && e.status === 401) await signOut();
      else setError(message(e));
    }
  }, [key, signOut]);

  useEffect(() => {
    setData(cache.get(key) as T | undefined);
    reload();
    return () => {
      request.current++;
    };
  }, [key, reload]);
  useLive((event) => {
    if (event.type === 'sync' || on.includes(event.type)) reload();
  });

  const update = useCallback(
    (change: (data: T) => T) => {
      request.current++;
      setData((current) => {
        if (current === undefined) return current;
        const next = change(current);
        cache.set(key, next);
        return next;
      });
    },
    [key],
  );
  const refresh = useCallback(async () => {
    setRefreshing(true);
    await reload();
    setRefreshing(false);
  }, [reload]);
  return { data, error, reload, update, refresh, refreshing };
}
