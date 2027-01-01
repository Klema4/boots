import * as SecureStore from 'expo-secure-store';
import { useFocusEffect } from 'expo-router';
import { useCallback, useState } from 'react';
import { useApi } from './session';
import { storedChoice, type ChatRoute } from './models';

// Only opaque IDs and model names are stored. Shared chats never inherit a
// private choice. An explicit server default ("null") overrides the last choice.
export function useSelection(bot: string, privateChat: boolean) {
  const { credentials } = useApi();
  const prefix = `boots.model.${credentials.principal}`;
  const key = `${prefix}.${bot}`;
  const last = `${prefix}.last`;
  const read = useCallback((): ChatRoute | undefined => {
    try {
      const explicit = SecureStore.getItem(key);
      return storedChoice(explicit, privateChat && explicit === null ? SecureStore.getItem(last) : null);
    } catch {}
  }, [key, last, privateChat]);
  const [saved, setSaved] = useState(() => ({ read, route: read() }));
  useFocusEffect(useCallback(() => setSaved({ read, route: read() }), [read]));
  const route = saved.read === read ? saved.route : read();
  const select = async (choice?: ChatRoute) => {
    const value = JSON.stringify(choice ?? null);
    await SecureStore.setItemAsync(key, value);
    if (privateChat) await SecureStore.setItemAsync(last, value);
    setSaved({ read, route: choice });
  };
  return { route, select };
}
