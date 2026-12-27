export type Bot = {
  id: string;
  name: string;
  instructions: string;
  owned: boolean;
  shared: boolean;
  is_global: boolean;
  last_reply_preview?: string | null;
  last_reply_at?: number | null;
  chat_model?: string | null;
  accent_color?: string | null;
  avatar_shape?: string | null;
};

export type Session = {
  id: string;
  bot_id: string;
  title?: string | null;
  message_count: number;
  last_message_at?: number | null;
  created_at: number;
};

export type Picture = { name: string; mime_type: string; data_base64: string };
export type Question = { question: string; options: string[]; multiple: boolean };
export type ToolResult = { connector: string; tool: string; summary: string; ok: boolean };
export type Dialogue = {
  sender: string;
  recipient: string;
  message: string;
  reply?: string | null;
  followups?: string[];
  interrupted?: boolean;
};

export type Message = {
  seq: number;
  role: 'user' | 'assistant' | 'system';
  content: string;
  created_at: number;
  author?: string | null;
  question?: Question | null;
  reactions: string[];
  images: Picture[];
  tool_results?: ToolResult[];
  routine?: { title: string; failed: boolean } | null;
  bot_exchange?: { dialogue?: Dialogue | null; route: string; summary: string; ok: boolean } | null;
};

export type MessagePage = {
  session_id: string;
  continuation_token: string;
  has_more?: boolean;
  replying?: boolean;
  messages: Message[];
};

export type StreamEvent = {
  type: string;
  text?: string;
  message?: string;
  continuation_token?: string;
  connector?: string;
  tool?: string;
  summary?: string;
  ok?: boolean;
  question?: Question;
  dialogue?: Dialogue;
};

export type LiveEvent =
  | { type: 'sync' | 'providers' | 'bots' | 'members' | 'routines' }
  | { type: 'chat'; bot_id: string; session_id: string; deleted: boolean };

export type Routine = {
  id: string;
  bot_id: string;
  session_id?: string | null;
  next?: string | null;
  paused: boolean | number;
  queued: boolean | number;
  status?: string | null;
  spec: {
    title: string;
    prompt: string;
    /** The prompt is sent as it is, without AI. */
    reminder?: boolean;
    write_tools?: string[];
    schedule: {
      timezone: string;
      start: string;
      times: string[];
      repeat: 'once' | 'daily' | 'weekly' | 'monthly';
      weekdays?: number[];
      until?: string | null;
    };
  };
};
export type RoutineRun = { id: number; started_at: number; status: string; result: string };

export type Memory = { id: string; content: string; category: string; from_chat: boolean };

export type Member = {
  id: string;
  name: string;
  avatar: string;
  admin: boolean;
  me: boolean;
  shares: string[];
  registration?: { public: boolean; password_required: boolean };
};

export type CatalogEntry = {
  id: string;
  name: string;
  category: string;
  description: string;
  accent_hex: string;
  auth_methods: string[];
  supports_write: boolean;
  requires_token?: boolean;
  token_label: string;
  token_placeholder: string;
  requires_base_url?: boolean;
  optional_base_url?: boolean;
  base_url_label?: string | null;
  base_url_placeholder?: string | null;
  default_base_url?: string | null;
  requires_username?: boolean;
  username_label?: string | null;
  username_placeholder?: string | null;
  requires_secondary_secret?: boolean;
  secondary_secret_label?: string | null;
  secondary_secret_placeholder?: string | null;
  setup_hint: string;
  capabilities?: string[];
  write_capabilities?: string[];
  allow_multiple?: boolean;
  tags?: string[];
  docs_url?: string | null;
};

export type McpPreset = {
  id: string;
  name: string;
  category: string;
  description: string;
  accent_hex: string;
  url: string;
  url_template?: boolean;
  auth_mode: string;
  auth_header?: string | null;
  token_label: string;
  token_placeholder: string;
  setup_hint: string;
  docs_url?: string;
  tags?: string[];
};

export type Catalog = {
  providers: CatalogEntry[];
  mcp_presets: McpPreset[];
  google_oauth?: { configured: boolean } | null;
};

export type Connector = {
  id: string;
  provider: string;
  label: string;
  category: string;
  status: string;
  account_label?: string | null;
  enabled: boolean;
  enabled_for_bot?: boolean;
  allow_write: boolean;
  supports_write: boolean;
  tools_count?: number;
  mcp_preset_id?: string | null;
  last_error?: string | null;
};

export type SignIn = { authorization_url: string; state: string; manual_callback?: boolean };

export type Computer = {
  state: string;
  runtime: string;
  configured: boolean;
  generation?: string | null;
  can_stop?: boolean;
  desktop?: boolean;
  inventory?: string | null;
  preview?: string | null;
};

export type Desktop = {
  seq: number;
  frame?: string | null;
  control: boolean;
  busy: boolean;
  retry_take?: boolean;
};

/** Chatting with bots on Discord. */
export type Discord = {
  enabled: boolean;
  online: boolean;
  problem?: string | null;
  user_name?: string | null;
  bot_id?: string | null;
  routines: boolean;
  server_url?: string | null;
  account_url?: string | null;
};
