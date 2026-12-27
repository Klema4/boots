import { fetch } from 'expo/fetch';
import type { Api } from './api';

export type VaultItem = {
  name: string;
  auth: 'basic' | 'bearer' | 'api_key';
  username: string;
  label: string;
  hint: string;
  endpoint: string;
  computer?: boolean;
};
export type VaultList = { revision: number; items: VaultItem[] };
type Save = { revision: number; original?: string; item: VaultItem; value: string };

export async function vaultRequest(api: Api, id: string, operation?: Save | { remove: string; revision: number }): Promise<VaultList> {
  const { server } = api.credentials;
  const url = new URL(server);
  if (url.protocol !== 'https:' && !(url.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname))) {
    throw new Error('Vault requires HTTPS or a local server.');
  }
  const suffix = operation && 'remove' in operation ? `/${encodeURIComponent(operation.remove)}?revision=${operation.revision}` : '';
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), 20_000);
  try {
    const response = await fetch(`${server}/v1/bots/${encodeURIComponent(id)}/vault${suffix}`, {
      method: !operation ? 'GET' : suffix ? 'DELETE' : 'POST',
      headers: { ...api.headers, 'Content-Type': 'application/json' },
      redirect: 'error',
      signal: abort.signal,
      body: operation && !suffix ? JSON.stringify(operation) : undefined,
    });
    if (!response.ok) {
      const body = await response.json().catch(() => null);
      throw new Error(body?.error || 'Check bot access and server version.');
    }
    return await response.json();
  } finally {
    clearTimeout(timer);
  }
}
