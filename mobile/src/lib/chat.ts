import type { ChatRoute } from './models';
import { useCallback, useEffect, useRef, useState } from 'react';
import { AppState } from 'react-native';
import { ApiError } from './api';
import { applyEvent, toLine, type Line } from './protocol';
import { message, useApi, useLive, useSession } from './session';
import type { MessagePage, Picture, StreamEvent } from './types';

const PAGE = 40;

/** The server reported that it could not finish the reply. */
class TurnError extends Error {}

/** One chat: loading by pages, sending, and recovering a reply after a lost connection. */
export function useChat(session: string | undefined, onError: (text: string) => void) {
  const api = useApi();
  const { signOut } = useSession();
  const [lines, setLines] = useState<Line[] | null>(null);
  const [hasMore, setHasMore] = useState(false);
  const [replying, setReplying] = useState(false);
  const sessionRef = useRef(session);
  sessionRef.current = session;
  const token = useRef('');
  const abort = useRef<AbortController | null>(null);
  const loadingOlder = useRef(false);
  const request = useRef(0);
  const count = useRef(PAGE);
  const report = useRef(onError);
  report.current = onError;

  const show = useCallback((page: MessagePage) => {
    token.current = page.continuation_token;
    count.current = Math.max(PAGE, page.messages.length);
    setLines(page.messages.filter((m) => m.role !== 'system').map(toLine));
    setHasMore(!!page.has_more);
    setReplying(!!page.replying);
  }, []);

  const reload = useCallback(async () => {
    // The open stream is newer than anything saved.
    if (!session || abort.current) return;
    const id = ++request.current;
    try {
      const page = await api.messages(session, Math.min(count.current, 500));
      if (id === request.current && !abort.current) show(page);
    } catch (e) {
      if (id !== request.current) return;
      if (e instanceof ApiError && e.status === 401) await signOut();
      else {
        setLines((current) => current ?? []);
        report.current(message(e));
      }
    }
  }, [api, session, show, signOut]);

  useEffect(() => {
    setLines(null);
    setReplying(false);
    count.current = PAGE;
    reload();
    return () => {
      request.current++;
      // The server finishes the reply on its own.
      abort.current?.abort();
      abort.current = null;
    };
  }, [reload]);

  useLive((event) => {
    if (event.type === 'sync' || (event.type === 'chat' && event.session_id === session && !event.deleted)) {
      reload();
    }
  });

  // A reply that continues without this phone is announced over the live socket. This is the
  // fallback for when the socket is still reconnecting.
  useEffect(() => {
    if (!replying) return;
    const timer = setInterval(() => {
      if (!abort.current && AppState.currentState === 'active') reload();
    }, 3000);
    return () => clearInterval(timer);
  }, [replying, reload]);

  const loadOlder = useCallback(async () => {
    const first = lines?.[0];
    if (!session || !hasMore || loadingOlder.current || !first) return;
    loadingOlder.current = true;
    const id = request.current;
    try {
      const page = await api.messages(session, PAGE, first.seq);
      if (id !== request.current) return;
      const older = page.messages.filter((m) => m.role !== 'system').map(toLine);
      count.current += page.messages.length;
      setLines((current) => [...older, ...(current ?? [])]);
      setHasMore(!!page.has_more);
    } catch (e) {
      report.current(message(e));
    } finally {
      loadingOlder.current = false;
    }
  }, [api, hasMore, lines, session]);

  /** Returns false when the message was not accepted and should stay in the input. */
  const send = useCallback(
    async (text: string, images: Picture[], route?: ChatRoute, reaction_to?: [number, string]): Promise<boolean> => {
      if (!session || abort.current) return false;
      const controller = new AbortController();
      abort.current = controller;
      request.current++;
      const last = lines?.[lines.length - 1]?.seq ?? 0;
      const now = Math.floor(Date.now() / 1000);
      const draft = (seq: number, role: 'user' | 'assistant', content: string): Line => ({
        key: `${seq}`, seq, role, content, created_at: now, reactions: [], images: [], tools: [],
      });
      const question: Line = { ...draft(last + 1, 'user', text), images };
      const complete: Line[] = [];
      let reply = draft(last + 2, 'assistant', '');
      if (!reaction_to) setLines((current) => [...(current ?? []), question, reply]);
      setReplying(true);

      let accepted = false;
      let finished = false;
      let frame: number | null = null;
      const paint = () => {
        frame = null;
        if (reaction_to) return;
        const next = [...complete, reply];
        setLines((current) => current && [...current.filter((l) => l.seq <= last + 1), ...next]);
      };
      const apply = (event: StreamEvent) => {
        if (event.type === 'turn.completed') {
          finished = true;
          token.current = event.continuation_token ?? token.current;
        } else if (event.type === 'message.break') {
          complete.push({ ...reply, content: reply.content.trimEnd() });
          reply = draft(reply.seq + 1, 'assistant', '');
        } else if (event.type === 'error') {
          throw new TurnError(event.message || 'The reply failed.');
        } else {
          reply = applyEvent(reply, event);
        }
      };
      try {
        const body = { continuation_token: token.current, message: text, images, route, reaction_to };
        for await (const events of api.reply(session, body, controller.signal)) {
          accepted = true;
          events.forEach(apply);
          // Tokens come faster than the screen refreshes.
          frame ??= requestAnimationFrame(paint);
        }
        if (!finished) throw new Error('The connection was lost.');
        if (frame !== null) cancelAnimationFrame(frame);
        if (controller.signal.aborted) return true;
        paint();
        setReplying(false);
        abort.current = null;
        // Replaces the drafts with the saved messages.
        reload();
        return true;
      } catch (e) {
        if (frame !== null) cancelAnimationFrame(frame);
        if (controller.signal.aborted) return true;
        abort.current = null;
        const rejected = e instanceof ApiError;
        if (rejected && e.status === 409) {
          report.current('This chat changed in the meantime. Send the message again.');
        } else if (rejected || e instanceof TurnError) {
          report.current(message(e));
        } else if (!accepted) {
          report.current('Cannot reach the server.');
        }
        // Otherwise only the connection dropped, which is normal when the phone sleeps.
        // The server keeps writing and the reload below picks the reply up.
        await reload();
        return !rejected && accepted;
      }
    },
    [api, lines, reload, session],
  );

  const stop = useCallback(async () => {
    if (!session) return;
    try {
      await api.stop(session);
    } catch (e) {
      // It has just finished.
      if (!(e instanceof ApiError && e.status === 409)) report.current(message(e));
    }
  }, [api, session]);

  const react = useCallback(
    async (seq: number, emoji: string, route?: ChatRoute, allowReply = true) => {
      if (!session) return;
      try {
        const { reactions, added } = await api.react(session, seq, emoji);
        if (sessionRef.current !== session) return;
        setLines((current) => current && current.map((l) => (l.seq === seq ? { ...l, reactions } : l)));
        if (allowReply && added && !replying && lines?.some((l) => l.seq === seq && l.role === 'assistant')) {
          await send('', [], route, [seq, emoji]);
        }
      } catch (e) {
        report.current(message(e));
      }
    },
    [api, session, lines, replying, send],
  );

  return { lines, hasMore, replying, send, stop, react, loadOlder };
}
