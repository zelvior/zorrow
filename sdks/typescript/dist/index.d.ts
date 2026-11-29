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
    headings: Array<{
        id: string;
        level: number;
        text: string;
    }>;
    links: Array<{
        id: string;
        href: string;
        text: string;
    }>;
    images: Array<{
        id: string;
        src?: string;
        alt?: string;
    }>;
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
    controls: Array<{
        id: string;
        role: string;
        tag: string;
        name?: string;
    }>;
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
export declare class ZorrowClient {
    private client;
    private transport;
    private connected;
    constructor();
    /**
     * Connect to the Zorrow MCP server via stdio.
     * The MCP server is the `zorrow mcp` subcommand of the `zorrow` binary.
     */
    connect(serverCommand?: string, serverArgs?: string[]): Promise<void>;
    /**
     * Disconnect from the server.
     */
    disconnect(): Promise<void>;
    get isConnected(): boolean;
    /**
     * Open a new page and navigate to a URL.
     */
    pageOpen(url: string): Promise<PageId>;
    /**
     * Observe a page with a specific mode.
     */
    pageObserve(page: number, options?: {
        mode?: 'semantic' | 'dom' | 'text';
        max_bytes?: number;
        max_nodes?: number;
        max_depth?: number;
    }): Promise<Observation>;
    /**
     * Navigate an existing page to a new URL.
     */
    pageNavigate(page: number, url: string): Promise<NavigationOutcome>;
    /**
     * Execute an action on a page.
     */
    pageExecute(page: number, action: Action): Promise<ActionResult>;
    /**
     * Close a page.
     */
    pageClose(page: number): Promise<void>;
    /**
     * Get the current URL of a page.
     */
    pageCurrentUrl(page: number): Promise<{
        url: string;
    }>;
    /**
     * Click an element by its ref ID.
     */
    click(page: number, refId: string): Promise<ActionResult>;
    /**
     * Type text into an element.
     */
    type(page: number, refId: string, text: string): Promise<ActionResult>;
    /**
     * Fill an input field (replaces content).
     */
    fill(page: number, refId: string, text: string): Promise<ActionResult>;
    /**
     * Clear an input field.
     */
    clear(page: number, refId: string): Promise<ActionResult>;
    /**
     * Select an option in a select element.
     */
    select(page: number, refId: string, value: string): Promise<ActionResult>;
    /**
     * Hover over an element.
     */
    hover(page: number, refId: string): Promise<ActionResult>;
    /**
     * Scroll the page.
     */
    scroll(page: number, byPixels: number): Promise<ActionResult>;
    /**
     * Press a key.
     */
    pressKey(page: number, key: string): Promise<ActionResult>;
    /**
     * Submit a form.
     */
    submit(page: number, refId: string): Promise<ActionResult>;
    /**
     * Navigate to a URL (action variant).
     */
    navigate(page: number, url: string): Promise<ActionResult>;
    /**
     * Evaluate JavaScript in the page.
     */
    evaluateJs(page: number, expression: string): Promise<ActionResult>;
    /**
     * Get the backend capabilities.
     */
    getCapabilities(): Promise<EngineCapabilities>;
    private callTool;
    private readResource;
    private parseToolResult;
}
export declare const zorrow: ZorrowClient;
//# sourceMappingURL=index.d.ts.map