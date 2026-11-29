"use strict";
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
Object.defineProperty(exports, "__esModule", { value: true });
exports.zorrow = exports.ZorrowClient = void 0;
const index_js_1 = require("@modelcontextprotocol/sdk/client/index.js");
const stdio_js_1 = require("@modelcontextprotocol/sdk/client/stdio.js");
/**
 * Main Zorrow client for TypeScript.
 * Connects to the Zorrow MCP server via stdio transport.
 */
class ZorrowClient {
    client;
    transport = null;
    connected = false;
    constructor() {
        this.client = new index_js_1.Client({
            name: 'zorrow-typescript-sdk',
            version: '0.1.0',
        }, {
            capabilities: {
                tools: {},
                resources: {},
            },
        });
    }
    /**
     * Connect to the Zorrow MCP server via stdio.
     * The MCP server is the `zorrow mcp` subcommand of the `zorrow` binary.
     */
    async connect(serverCommand = 'zorrow', serverArgs = ['mcp']) {
        if (this.connected) {
            return;
        }
        this.transport = new stdio_js_1.StdioClientTransport({
            command: serverCommand,
            args: serverArgs,
        });
        await this.client.connect(this.transport);
        this.connected = true;
    }
    /**
     * Disconnect from the server.
     */
    async disconnect() {
        if (this.transport) {
            await this.client.close();
            this.connected = false;
        }
    }
    get isConnected() {
        return this.connected;
    }
    // ========== Page operations ==========
    /**
     * Open a new page and navigate to a URL.
     */
    async pageOpen(url) {
        const result = await this.callTool('page.open', { url });
        return this.parseToolResult(result);
    }
    /**
     * Observe a page with a specific mode.
     */
    async pageObserve(page, options) {
        const result = await this.callTool('page.observe', {
            page,
            ...options,
        });
        return this.parseToolResult(result);
    }
    /**
     * Navigate an existing page to a new URL.
     */
    async pageNavigate(page, url) {
        const result = await this.callTool('page.navigate', { page, url });
        return this.parseToolResult(result);
    }
    /**
     * Execute an action on a page.
     */
    async pageExecute(page, action) {
        const result = await this.callTool('page.execute', { page, action });
        return this.parseToolResult(result);
    }
    /**
     * Close a page.
     */
    async pageClose(page) {
        await this.callTool('page.close', { page });
    }
    /**
     * Get the current URL of a page.
     */
    async pageCurrentUrl(page) {
        const result = await this.callTool('page.current_url', { page });
        return this.parseToolResult(result);
    }
    // ========== Convenience action helpers ==========
    /**
     * Click an element by its ref ID.
     */
    async click(page, refId) {
        return this.pageExecute(page, { kind: 'click', ref_id: refId });
    }
    /**
     * Type text into an element.
     */
    async type(page, refId, text) {
        return this.pageExecute(page, { kind: 'type', ref_id: refId, text });
    }
    /**
     * Fill an input field (replaces content).
     */
    async fill(page, refId, text) {
        return this.pageExecute(page, { kind: 'fill', ref_id: refId, text });
    }
    /**
     * Clear an input field.
     */
    async clear(page, refId) {
        return this.pageExecute(page, { kind: 'clear', ref_id: refId });
    }
    /**
     * Select an option in a select element.
     */
    async select(page, refId, value) {
        return this.pageExecute(page, { kind: 'select', ref_id: refId, value });
    }
    /**
     * Hover over an element.
     */
    async hover(page, refId) {
        return this.pageExecute(page, { kind: 'hover', ref_id: refId });
    }
    /**
     * Scroll the page.
     */
    async scroll(page, byPixels) {
        return this.pageExecute(page, { kind: 'scroll', by_pixels: byPixels });
    }
    /**
     * Press a key.
     */
    async pressKey(page, key) {
        return this.pageExecute(page, { kind: 'press_key', key });
    }
    /**
     * Submit a form.
     */
    async submit(page, refId) {
        return this.pageExecute(page, { kind: 'submit', ref_id: refId });
    }
    /**
     * Navigate to a URL (action variant).
     */
    async navigate(page, url) {
        return this.pageExecute(page, { kind: 'navigate', url });
    }
    /**
     * Evaluate JavaScript in the page.
     */
    async evaluateJs(page, expression) {
        return this.pageExecute(page, { kind: 'evaluate_js', expression });
    }
    // ========== Resources ==========
    /**
     * Get the backend capabilities.
     */
    async getCapabilities() {
        const result = await this.readResource('zorrow://capabilities');
        if (result.contents.length === 0) {
            throw new Error('No capabilities resource returned');
        }
        const content = result.contents[0];
        if ('text' in content) {
            return JSON.parse(content.text);
        }
        throw new Error('Unexpected resource content format');
    }
    // ========== Private helpers ==========
    async callTool(name, arguments_) {
        if (!this.connected) {
            throw new Error('Not connected. Call connect() first.');
        }
        return this.client.callTool({ name, arguments: arguments_ });
    }
    async readResource(uri) {
        if (!this.connected) {
            throw new Error('Not connected. Call connect() first.');
        }
        return this.client.readResource({ uri });
    }
    parseToolResult(result) {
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
            return JSON.parse(first.text);
        }
        throw new Error('Unexpected tool result content type');
    }
}
exports.ZorrowClient = ZorrowClient;
// Export a default instance for convenience
exports.zorrow = new ZorrowClient();
//# sourceMappingURL=index.js.map