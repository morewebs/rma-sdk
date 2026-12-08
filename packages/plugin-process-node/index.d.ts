export interface ProcessPluginInitParams {
  protocol: 1;
  openremote: string;
  plugin: {
    id: string;
    name: string;
    version: string | null;
    root: string;
    data: string;
    scope: 'global' | 'machine' | 'project_local' | 'project';
  };
  powers: string[];
  settings: Record<string, unknown>;
  platform: 'windows' | 'macos' | 'linux';
}

export interface ToolCallParams {
  name: string;
  arguments: Record<string, unknown>;
  chat: {
    id: string;
    workspace: string | null;
    harness?: string | null;
    model?: string | null;
  };
}

export interface McpContentItem {
  type: 'text' | 'image' | string;
  text?: string;
  data?: string;
  mimeType?: string;
  [key: string]: unknown;
}

export interface ToolCallResult {
  content: McpContentItem[];
  isError?: boolean;
}

export interface ProcessPluginContext {
  readonly init: ProcessPluginInitParams | null;
  readonly settings: Record<string, unknown>;
  log(level: 'debug' | 'info' | 'warn' | 'error', message: string): void;
  callHost<T = unknown>(method: string, params?: Record<string, unknown>): Promise<T>;
  readonly chats: {
    list(): Promise<{ chats: Record<string, unknown>[] }>;
    read(chat: string): Promise<{ text: string }>;
    start(params: {
      harness: string;
      workspace?: string;
      model?: string;
      effort?: string;
      prompt?: string;
    }): Promise<{ chat: string }>;
    prompt(chat: string, text: string): Promise<{ queued: true }>;
    stop(chat: string): Promise<{ stopped: true }>;
  };
}

export type ToolHandler = (
  args: Record<string, unknown>,
  params: ToolCallParams,
  ctx: ProcessPluginContext,
) => Promise<ToolCallResult | string> | ToolCallResult | string;

export type UiRequestHandler = (
  params: Record<string, unknown>,
  ctx: ProcessPluginContext,
) => Promise<unknown> | unknown;

export interface ProcessPluginOptions {
  tools?: Record<string, ToolHandler>;
  uiRequests?: Record<string, UiRequestHandler>;
  onInitialize?: (params: ProcessPluginInitParams, ctx: ProcessPluginContext) => void | Promise<void>;
  onSettingsChanged?: (settings: Record<string, unknown>, ctx: ProcessPluginContext) => void | Promise<void>;
  input?: NodeJS.ReadableStream;
  output?: NodeJS.WritableStream;
}

export function textResult(text: string, isError?: boolean): ToolCallResult;
export function jsonResult(value: unknown, isError?: boolean): ToolCallResult;
export function startProcessPlugin(options: ProcessPluginOptions): {
  context: ProcessPluginContext;
  done: Promise<void>;
};

export interface HarnessDriverOptions {
  probe: () => Promise<{ available: boolean; version?: string | null; signed_in?: boolean | null; reason?: string | null }> | { available: boolean; version?: string | null; signed_in?: boolean | null; reason?: string | null };
  catalog?: () => Promise<{ captured_at: number; default?: string | null; models: Record<string, unknown>[] }> | { captured_at: number; default?: string | null; models: Record<string, unknown>[] };
  commands?: (workspace: string) => Promise<{ commands?: Record<string, unknown>[]; agents?: Record<string, unknown>[]; reason?: string }> | { commands?: Record<string, unknown>[]; agents?: Record<string, unknown>[]; reason?: string };
  onSpawn: (cmd: Record<string, unknown>, emit: (event: Record<string, unknown>) => void) => void | Promise<void>;
  onPrompt: (cmd: { text: string }, emit: (event: Record<string, unknown>) => void) => void | Promise<void>;
  onInterrupt?: (emit: (event: Record<string, unknown>) => void) => void | Promise<void>;
  onAnswer?: (cmd: { harness_ref: string; choice: string }, emit: (event: Record<string, unknown>) => void) => void | Promise<void>;
  onSettings?: (cmd: { model?: string | null; effort?: string | null; fast?: boolean | null }, emit: (event: Record<string, unknown>) => void) => void | Promise<void>;
  onShutdown?: (emit: (event: Record<string, unknown>) => void) => void | Promise<void>;
  argv?: string[];
  input?: NodeJS.ReadableStream;
  output?: NodeJS.WritableStream;
}

export function runHarnessDriver(options: HarnessDriverOptions): Promise<void>;
