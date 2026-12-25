import { AppState } from 'react-native';
import type { Credentials } from './api';
import type { LiveEvent } from './types';

type Listener = (event: LiveEvent) => void;

/** Keeps one socket open while the app is visible and reports what changed on the server. */
export class Live {
  private socket: WebSocket | null = null;
  private listeners = new Set<Listener>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private delay = 1000;
  private closed = false;
  private appState;

  constructor(private credentials: Credentials) {
    this.appState = AppState.addEventListener('change', (state) => {
      if (state === 'active') this.reconnect();
      // Android freezes background sockets without closing them.
      else if (state === 'background') this.disconnect();
    });
    this.connect();
  }

  on(listener: Listener) {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  close() {
    this.closed = true;
    this.appState.remove();
    this.disconnect();
  }

  private disconnect() {
    clearTimeout(this.timer);
    const socket = this.socket;
    this.socket = null;
    socket?.close();
  }

  private reconnect() {
    this.disconnect();
    this.delay = 1000;
    this.connect();
  }

  private connect() {
    if (this.closed) return;
    const url = `${this.credentials.server.replace(/^http/, 'ws')}/v1/live`;
    // React Native accepts headers here, which browsers do not.
    const socket = new (WebSocket as unknown as new (
      url: string,
      protocols: string[],
      options: { headers: Record<string, string> },
    ) => WebSocket)(url, [], { headers: { Authorization: `Bearer ${this.credentials.token}` } });
    this.socket = socket;
    socket.onmessage = ({ data }) => {
      this.delay = 1000;
      try {
        const event = JSON.parse(String(data)) as LiveEvent;
        this.listeners.forEach((listener) => listener(event));
      } catch {}
    };
    socket.onclose = () => {
      if (this.socket !== socket || this.closed) return;
      this.socket = null;
      this.timer = setTimeout(() => this.connect(), this.delay);
      this.delay = Math.min(this.delay * 2, 30_000);
    };
  }
}
