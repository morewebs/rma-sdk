#!/usr/bin/env node
/**
 * Minimal Agent Client Protocol (ACP) JSON-RPC 2.0 stdio agent compatible with
 * RMA's `openremote-acp` driver.
 *
 * Place an entry pointing to this script in `~/.openremote/acp-harnesses.json`
 * (using an absolute path for `args[0]`) and restart the RMA daemon.
 */

import { createInterface } from 'node:readline';

const prefix = process.env.ECHO_ACP_PREFIX || 'EchoACP';
let sessionCounter = 0;

function write(msg) {
  process.stdout.write(`${JSON.stringify(msg)}\n`);
}

const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on('line', (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;
  let req;
  try {
    req = JSON.parse(trimmed);
  } catch {
    return;
  }
  const { id, method, params = {} } = req;

  if (method === 'initialize') {
    write({
      jsonrpc: '2.0',
      id,
      result: {
        protocolVersion: params.protocolVersion ?? 1,
        agentInfo: { name: 'echo-acp', version: '0.1.0' },
        agentCapabilities: { loadSession: true },
      },
    });
    return;
  }

  if (method === 'session/new') {
    const sessionId = `acp-session-${++sessionCounter}`;
    write({ jsonrpc: '2.0', id, result: { sessionId } });
    return;
  }

  if (method === 'session/load') {
    write({ jsonrpc: '2.0', id, result: {} });
    return;
  }

  if (method === 'session/prompt') {
    const parts = Array.isArray(params.prompt) ? params.prompt : [];
    const text = parts
      .map((p) => (typeof p === 'string' ? p : p?.text ?? ''))
      .filter(Boolean)
      .join('\n');
    write({
      jsonrpc: '2.0',
      method: 'session/update',
      params: {
        sessionId: params.sessionId,
        update: {
          sessionUpdate: 'agent_message_chunk',
          content: { type: 'text', text: `[${prefix}] ${text}` },
        },
      },
    });
    write({ jsonrpc: '2.0', id, result: { stopReason: 'end_turn' } });
    return;
  }

  if (method === 'session/cancel') {
    return;
  }

  if (id !== undefined) {
    write({
      jsonrpc: '2.0',
      id,
      error: { code: -32601, message: `Unsupported ACP method: ${method}` },
    });
  }
});
