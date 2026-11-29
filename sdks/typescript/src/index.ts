/**
 * Zorrow TypeScript SDK — AI agent browser runtime via MCP.
 *
 * Usage:
 * ```typescript
 * import { ZorrowClient } from '@zelvior/zorrow-sdk';
 *
 * const client = new ZorrowClient();
 * await client.connect();
 *
 * const page = await client.page.open('https://example.com');
 * const observation = await client.page.observe(page.id, { mode: 'semantic' });
 * await client.page.execute(page.id, { kind: 'click', ref_id: observation.headings[0]?.id });
 * ```
 */

import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport } from '@modelcontextprotocol/sdk/client/stdio.js';
import { CallToolResult, ReadResourceResult } from '@modelcontextprotocol/sdk/types.js';

// Zorrow protocol types
export interface PageId {
  id: number;
}

export interface NavigationOutcome {
  url: string;
  final_url?: string;
  status?: number;
  redirected: boolean;
  bytes_received: number;
  content_type?: string;
}

export interface ActionResult {
  ok: boolean;
  verification: 'performed' | 'verified' | 'unsupported' | 'failed';
  detail?: string;
  ref_id?: string;
}

export interface ObservationMode {
  mode: 'semantic' | 'dom' | 'text';
}

export interface SemanticSnapshot {
  mode: 'semantic';
  url: string;
  revision: number;
  title?: string;
  stats: {
    headings: number;
    links: number;
    images: number;
    forms: number;
    fields: number;
    controls: number;
    text_bytes: number;
  };
  headings: Array<{ id: string; level: number; text: string }>;
  links: Array<{ id: string; href: string; text: string }>;
  images: Array<{ id: string; src?: string; alt?: string }>;
  forms: Array<{
    id: string;
    method?: string;
    action?: string;
    fields: Array<{
      id: string;
      name?: string;
      kind?: string;
      label?: string;
      required: boolean;
      value?: string;
    }>;
  }>;
  controls: Array<{ id: string; role: string; tag: string; name?: string }>;
  text?: string;
}

export interface DomOutline {
  mode: 'dom';
  url: string;
  revision: number;
  nodes: Array<{
    id: string;
    depth: number;
    tag: string;
    node_id_attr?: string;
    class?: string;
    text?: string;
  }>;
}

export interface TextObservation {
  mode: 'text';
  url: string;
  revision: number;
  text: string;
}

export type Observation = SemanticSnapshot | DomOutline | TextObservation;

export interface Action {
  kind: string;
  ref_id?: string;
  text?: string;
  value?: string;
  by_pixels?: number;
  key?: string;
  url?: string;
  full_page?: boolean;
  expression?: string;
  path?: string;
}

export interface EngineCapabilities {
  backend_id: string;
  backend_version: string;
  javascript: 'none' | 'partial' | 'full';
  css: 'none' | 'partial' | 'full';
  layout: 'none' | 'partial' | 'full';
  rendering: 'none' | 'partial' | 'full';
  storage: 'none' | 'partial' | 'full';
  network: 'none' | 'partial' | 'full';
  screenshots: boolean;
  downloads: boolean;
  js_evaluation: boolean;
  form_interaction: boolean;
  observation_modes: string[];
  notes: string[];
}

/**
 * Main Zorrow client for TypeScript.
 * Connects to the Zorrow MCP server via stdio transport.
 */
export class ZorrowClient {
  private client: Client;
  private transport: StdioClientTransport | null = null;
  private connected = false;

  constructor() {
    this.client = new Client(
      {
        name: 'zorrow-typescript-sdk',
        version: '0.1.0',
      },
      {
        capabilities: {
          tools: {},
          resources: {},
        },
      }
    );
  }

  /**
   * Connect to the Zorrow MCP server via stdio.
   * The MCP server is the `zorrow mcp` subcommand of the `zorrow` binary.
   */
  async connect(serverCommand: string = 'zorrow', serverArgs: string[] = ['mcp']): Promise<void> {
    if (this.connected) {
      return;
    }

    this.transport = new StdioClientTransport({
      command: serverCommand,
      args: serverArgs,
    });

    await this.client.connect(this.transport);
    this.connected = true;
  }

  /**
   * Disconnect from the server.
   */
  async disconnect(): Promise<void> {
    if (this.transport) {
      await this.client.close();
      this.connected = false;
    }
  }

  get isConnected(): boolean {
    return this.connected;
  }

  // ========== Page operations ==========

  /**
   * Open a new page and navigate to a URL.
   */
  async pageOpen(url: string): Promise<PageId> {
    const result = await this.callTool('page.open', { url });
    return this.parseToolResult<PageId>(result);
  }

  /**
   * Observe a page with a specific mode.
   */
  async pageObserve(page: number, options?: {
    mode?: 'semantic' | 'dom' | 'text';
    max_bytes?: number;
    max_nodes?: number;
    max_depth?: number;
  }): Promise<Observation> {
    const result = await this.callTool('page.observe', {
      page,
      ...options,
    });
    return this.parseToolResult<Observation>(result);
  }

  /**
   * Navigate an existing page to a new URL.
   */
  async pageNavigate(page: number, url: string): Promise<NavigationOutcome> {
    const result = await this.callTool('page.navigate', { page, url });
    return this.parseToolResult<NavigationOutcome>(result);
  }

  /**
   * Execute an action on a page.
   */
  async pageExecute(page: number, action: Action): Promise<ActionResult> {
    const result = await this.callTool('page.execute', { page, action });
    return this.parseToolResult<ActionResult>(result);
  }

  /**
   * Close a page.
   */
  async pageClose(page: number): Promise<void> {
    await this.callTool('page.close', { page });
  }

  /**
   * Get the current URL of a page.
   */
  async pageCurrentUrl(page: number): Promise<{ url: string }> {
    const result = await this.callTool('page.current_url', { page });
    return this.parseToolResult<{ url: string }>(result);
  }

  // ========== Convenience action helpers ==========

  /**
   * Click an element by its ref ID.
   */
  async click(page: number, refId: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'click', ref_id: refId });
  }

  /**
   * Type text into an element.
   */
  async type(page: number, refId: string, text: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'type', ref_id: refId, text });
  }

  /**
   * Fill an input field (replaces content).
   */
  async fill(page: number, refId: string, text: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'fill', ref_id: refId, text });
  }

  /**
   * Clear an input field.
   */
  async clear(page: number, refId: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'clear', ref_id: refId });
  }

  /**
   * Select an option in a select element.
   */
  async select(page: number, refId: string, value: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'select', ref_id: refId, value });
  }

  /**
   * Hover over an element.
   */
  async hover(page: number, refId: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'hover', ref_id: refId });
  }

  /**
   * Scroll the page.
   */
  async scroll(page: number, byPixels: number): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'scroll', by_pixels: byPixels });
  }

  /**
   * Press a key.
   */
  async pressKey(page: number, key: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'press_key', key });
  }

  /**
   * Submit a form.
   */
  async submit(page: number, refId: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'submit', ref_id: refId });
  }

  /**
   * Navigate to a URL (action variant).
   */
  async navigate(page: number, url: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'navigate', url });
  }

  /**
   * Evaluate JavaScript in the page.
   */
  async evaluateJs(page: number, expression: string): Promise<ActionResult> {
    return this.pageExecute(page, { kind: 'evaluate_js', expression });
  }

  // ========== Resources ==========

  /**
   * Get the backend capabilities.
   */
  async getCapabilities(): Promise<EngineCapabilities> {
    const result = await this.readResource('zorrow://capabilities');
    if (result.contents.length === 0) {
      throw new Error('No capabilities resource returned');
    }
    const content = result.contents[0];
    if ('text' in content) {
      return JSON.parse(content.text) as EngineCapabilities;
    }
    throw new Error('Unexpected resource content format');
  }

  // ========== Private helpers ==========

  private async callTool(name: string, arguments_: Record<string, unknown>): Promise<CallToolResult> {
    if (!this.connected) {
      throw new Error('Not connected. Call connect() first.');
    }
    return this.client.callTool({ name, arguments: arguments_ });
  }

  private async readResource(uri: string): Promise<ReadResourceResult> {
    if (!this.connected) {
      throw new Error('Not connected. Call connect() first.');
    }
    return this.client.readResource({ uri });
  }

  private parseToolResult<T>(result: CallToolResult): T {
    if (result.isError) {
      const errorText = result.content
        .map(c => 'text' in c ? c.text : '')
        .join('\n');
      throw new Error(`Tool error: ${errorText}`);
    }
    if (result.content.length === 0) {
      throw new Error('Empty tool result');
    }
    const first = result.content[0];
    if ('text' in first) {
      return JSON.parse(first.text) as T;
    }
    throw new Error('Unexpected tool result content type');
  }
}

// Export a default instance for convenience
export const zorrow = new ZorrowClient();