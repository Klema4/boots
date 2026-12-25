// Plain functions without React Native imports, so they run in Node tests.
import type { Dialogue, Message, StreamEvent } from './types.ts';

/** Splits a stream into complete NDJSON lines. Bytes of one character may arrive separately. */
export class LineReader {
  private decoder = new TextDecoder();
  private rest = '';

  push(chunk: Uint8Array): StreamEvent[] {
    const lines = (this.rest + this.decoder.decode(chunk, { stream: true })).split('\n');
    this.rest = lines.pop() ?? '';
    return lines.flatMap(parse);
  }

  end(): StreamEvent[] {
    const line = this.rest + this.decoder.decode();
    this.rest = '';
    return parse(line);
  }
}

function parse(line: string): StreamEvent[] {
  if (!line.trim()) return [];
  try {
    return [JSON.parse(line) as StreamEvent];
  } catch {
    return [];
  }
}

export type Activity = {
  connector: string;
  tool: string;
  summary: string;
  done: boolean;
  ok: boolean;
};

/** A message as shown in the chat, saved or still being written. */
export type Line = Omit<Message, 'tool_results' | 'bot_exchange'> & {
  key: string;
  tools: Activity[];
  dialogue?: Dialogue | null;
};

export function toLine(message: Message): Line {
  const { tool_results = [], bot_exchange, ...rest } = message;
  const tools = tool_results.map((tool) => ({ ...tool, done: true }));
  if (bot_exchange && !bot_exchange.dialogue) {
    const { route, summary, ok } = bot_exchange;
    tools.push({ connector: route, tool: 'message_bot', summary, ok, done: true });
  }
  return {
    ...rest,
    reactions: rest.reactions ?? [],
    images: rest.images ?? [],
    key: String(message.seq),
    tools,
    dialogue: bot_exchange?.dialogue,
  };
}

export function applyEvent(line: Line, event: StreamEvent): Line {
  switch (event.type) {
    case 'text.delta':
      return { ...line, content: line.content + (event.text ?? '') };
    case 'question':
      return { ...line, question: event.question };
    case 'dialogue.updated':
      return { ...line, dialogue: event.dialogue };
    case 'tool.started': {
      const { connector = '', tool = '', summary = '' } = event;
      const tools = [...line.tools, { connector, tool, summary, done: false, ok: true }];
      return { ...line, tools, dialogue: event.dialogue ?? line.dialogue };
    }
    case 'tool.completed': {
      const { connector = '', tool = '', summary = '', ok = false } = event;
      const finished = { connector, tool, summary, done: true, ok };
      // Several calls of one tool can run at once. They finish in the order they started.
      const index = line.tools.findIndex((t) => !t.done && t.tool === tool);
      const tools =
        index < 0
          ? [...line.tools, finished]
          : line.tools.map((t, i) => (i === index ? finished : t));
      return { ...line, tools, dialogue: event.dialogue ?? line.dialogue };
    }
    default:
      return line;
  }
}

export type Span = { kind: 'text' | 'bold' | 'code' | 'link'; text: string };
export type Block =
  | { kind: 'code'; text: string }
  | { kind: 'item'; marker: string; spans: Span[] }
  | { kind: 'text'; spans: Span[] };

const INLINE = /\*\*(.+?)\*\*|`([^`]+)`|(https?:\/\/[^\s<>"')\]]*[^\s<>"')\].,;:!?])/g;

export function spans(text: string): Span[] {
  const out: Span[] = [];
  let last = 0;
  for (const match of text.matchAll(INLINE)) {
    if (match.index > last) out.push({ kind: 'text', text: text.slice(last, match.index) });
    if (match[1] !== undefined) out.push({ kind: 'bold', text: match[1] });
    else if (match[2] !== undefined) out.push({ kind: 'code', text: match[2] });
    else out.push({ kind: 'link', text: match[3] });
    last = match.index + match[0].length;
  }
  if (last < text.length) out.push({ kind: 'text', text: text.slice(last) });
  return out;
}

/** The subset of Markdown the server asks models to use. */
export function blocks(text: string): Block[] {
  const out: Block[] = [];
  let code: string[] | null = null;
  let prose: string[] = [];
  const flush = () => {
    const joined = prose.join('\n').trim();
    if (joined) out.push({ kind: 'text', spans: spans(joined) });
    prose = [];
  };
  for (const line of text.split(/\r?\n/)) {
    if (line.trimStart().startsWith('```')) {
      if (code) {
        out.push({ kind: 'code', text: code.join('\n') });
        code = null;
      } else {
        flush();
        code = [];
      }
    } else if (code) {
      code.push(line);
    } else {
      const item = /^\s*(?:[-*•]|(\d+[.)]))\s+(.*)$/.exec(line);
      if (item) {
        flush();
        out.push({ kind: 'item', marker: item[1] ?? '•', spans: spans(item[2]) });
      } else if (!line.trim()) {
        flush();
      } else {
        prose.push(line);
      }
    }
  }
  if (code) out.push({ kind: 'code', text: code.join('\n') });
  flush();
  return out;
}

/** The text without its formatting, for short previews. */
export const plain = (text: string) =>
  blocks(text)
    .map((b) => (b.kind === 'code' ? b.text : (b.kind === 'item' ? `${b.marker} ` : '') + b.spans.map((s) => s.text).join('')))
    .join('\n');

/** Accepts what people type: a bare host, a pasted address with a path, or a full URL. */
export function serverUrl(input: string): string | null {
  let text = input.trim();
  if (!text) return null;
  if (!/^[a-z]+:\/\//i.test(text)) {
    const host = text.split(/[/:]/)[0];
    const local =
      /^(localhost|\d+\.\d+\.\d+\.\d+)$/.test(host) || host.endsWith('.local') || !host.includes('.');
    text = `${local ? 'http' : 'https'}://${text}`;
  }
  const match = /^(https?):\/\/([a-z0-9.-]+|\[[0-9a-f:]+\])(:\d{1,5})?(?:[/?#]|$)/i.exec(text);
  if (!match) return null;
  return `${match[1].toLowerCase()}://${match[2].toLowerCase()}${match[3] ?? ''}`;
}

/** Reads `boots://pair?server=…&code=…` from the QR code shown by the desktop app. */
export function pairingLink(link: string): { server: string; code: string } | null {
  const match = /^boots:\/\/\/?pair\?(.*)$/i.exec(link.trim());
  if (!match) return null;
  const query = new Map(
    match[1].split('&').map((part) => {
      const [key, value = ''] = part.split('=');
      return [key, decodeURIComponent(value.replace(/\+/g, ' '))] as const;
    }),
  );
  const server = serverUrl(query.get('server') ?? '');
  const code = query.get('code')?.trim();
  return server && code ? { server, code } : null;
}

/** What the bot is doing right now, in a few words. */
export function activity(last: Line | undefined, replying: boolean): string | null {
  if (!replying) return null;
  if (last?.role !== 'assistant') return 'Thinking…';
  const running = last.tools.findLast((t) => !t.done);
  if (running) return running.summary || [running.connector, running.tool.replace(/_/g, ' ')].filter(Boolean).join(' · ');
  return last.content ? 'Writing…' : 'Thinking…';
}

const QUOTE = /^> ([^\n]+)\n\n([\s\S]*)$/;

/** The desktop app sends a reply as a quoted first line, so this one does too. */
export function withQuote(quote: string, text: string) {
  const line = plain(splitQuote(quote).text).split(/\s+/).filter(Boolean).join(' ');
  if (!line) return text;
  const letters = [...line];
  return `> ${letters.length > 220 ? `${letters.slice(0, 220).join('')}…` : line}\n\n${text}`;
}

/** What a message replies to, and the message itself. */
export function splitQuote(content: string): { quote: string | null; text: string } {
  const match = QUOTE.exec(content);
  return match ? { quote: match[1], text: match[2] } : { quote: null, text: content };
}

const GROUP_SECONDS = 10 * 60;

/** Whether `next` continues what the same author wrote just before, so that the two belong together. */
export const together = (line: Line | undefined, next: Line | undefined) =>
  !!line && !!next && line.role === next.role && line.author === next.author
  && !next.routine && !next.dialogue && !next.tools.length && !line.reactions.length
  // Emoji on their own have no bubble to join.
  && !onlyEmoji(line.content) && !onlyEmoji(next.content)
  && next.created_at - line.created_at < GROUP_SECONDS;

const EMOJI = /^[\u{1F000}-\u{1FAFF}\u{2190}-\u{21FF}\u{2300}-\u{27BF}\u{2B00}-\u{2BFF}\u{E0020}-\u{E007F}\u{FE0F}\u{200D}\s]+$/u;

/** Up to three emoji and nothing else. They are shown large, without a bubble. */
export function onlyEmoji(text: string) {
  const said = text.trim();
  if (!said || said.length > 30 || !EMOJI.test(said)) return false;
  // Skin tones and joined emoji count as one.
  const whole = said.replace(/[\u{1F3FB}-\u{1F3FF}\u{FE0F}\s]/gu, '').replace(/\u{200D}./gu, '');
  return [...whole].length <= 3;
}
