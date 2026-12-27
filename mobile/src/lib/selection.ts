import * as SecureStore from 'expo-secure-store';
import { useFocusEffect } from 'expo-router';
import { useCallback, useState } from 'react';
import { useApi } from './session';
import type { ChatRoute } from './models';

// Only an opaque key ID or a provider name is saved. The server verifies
// access on every turn, including after a key is removed or a bot is shared.
export function useSelection(bot: string) {
  const { credentials } = useApi();
  const key = `boots.model.${credentials.principal}.${bot}`;
  const read = useCallback((): ChatRoute | undefined => {
    try {
      const raw = SecureStore.getItem(key);
      if (raw) return JSON.parse(raw);
    } catch {}
  }, [key]);
  const [route, setRoute] = useState(read);
  useFocusEffect(useCallback(() => setRoute(read()), [read]));
  const select = async (choice?: ChatRoute) => {
    if (choice) await SecureStore.setItemAsync(key, JSON.stringify(choice));
    else await SecureStore.deleteItemAsync(key);
    setRoute(choice);
  };
  return { route, select };
}
