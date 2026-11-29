"""Zorrow Python client for MCP communication."""

import asyncio
import json
import subprocess
from typing import Any, List, Optional, Union

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from .types import (
    PageId,
    NavigationOutcome,
    ActionResult,
    Observation,
    SemanticSnapshot,
    DomOutline,
    TextObservation,
    Action,
    EngineCapabilities,
)


class ZorrowClient:
    """
    Main Zorrow client for Python.
    Connects to the Zorrow MCP server via stdio transport.
    """

    def __init__(self, server_command: str = "zorrow", server_args: Optional[List[str]] = None):
        # The MCP server is the `zorrow mcp` subcommand of the `zorrow` binary.
        self.server_command = server_command
        self.server_args: List[str] = server_args if server_args is not None else ["mcp"]
        self.session: Optional[ClientSession] = None
        self._read_stream = None
        self._write_stream = None
        self._process: Optional[subprocess.Popen] = None
        self.connected = False

    async def connect(self) -> None:
        """Connect to the Zorrow MCP server via stdio."""
        if self.connected:
            return

        self._process = subprocess.Popen(
            [self.server_command] + self.server_args,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )

        # Create MCP client session
        self._read_stream, self._write_stream = stdio_client(
            StdioServerParameters(
                command=self.server_command,
                args=self.server_args,
            )
        )

        self.session = ClientSession(self._read_stream, self._write_stream)
        await self.session.initialize()
        self.connected = True

    async def disconnect(self) -> None:
        """Disconnect from the server."""
        if self.session:
            await self.session.close()
        if self._process:
            self._process.terminate()
            await asyncio.sleep(0.1)
            if self._process.poll() is None:
                self._process.kill()
        self.connected = False

    async def __aenter__(self) -> "ZorrowClient":
        await self.connect()
        return self

    async def __aexit__(self, exc_type, exc_val, exc_tb) -> None:
        await self.disconnect()

    # ========== Page operations ==========

    async def page_open(self, url: str) -> PageId:
        """Open a new page and navigate to a URL."""
        result = await self._call_tool("page.open", {"url": url})
        return PageId.model_validate(json.loads(result[0].text))

    async def page_observe(
        self,
        page: int,
        mode: str = "semantic",
        max_bytes: Optional[int] = None,
        max_nodes: Optional[int] = None,
        max_depth: Optional[int] = None,
    ) -> Observation:
        """Observe a page with a specific mode."""
        args: dict[str, Any] = {"page": page}
        if mode:
            args["mode"] = mode
        if max_bytes is not None:
            args["max_bytes"] = max_bytes
        if max_nodes is not None:
            args["max_nodes"] = max_nodes
        if max_depth is not None:
            args["max_depth"] = max_depth

        result = await self._call_tool("page.observe", args)
        return self._parse_observation(result[0].text)

    async def page_navigate(self, page: int, url: str) -> NavigationOutcome:
        """Navigate an existing page to a new URL."""
        result = await self._call_tool("page.navigate", {"page": page, "url": url})
        return NavigationOutcome.model_validate(json.loads(result[0].text))

    async def page_execute(self, page: int, action: Action) -> ActionResult:
        """Execute an action on a page."""
        result = await self._call_tool("page.execute", {"page": page, "action": action.model_dump(exclude_none=True)})
        return ActionResult.model_validate(json.loads(result[0].text))

    async def page_close(self, page: int) -> None:
        """Close a page."""
        await self._call_tool("page.close", {"page": page})

    async def page_current_url(self, page: int) -> dict[str, str]:
        """Get the current URL of a page."""
        result = await self._call_tool("page.current_url", {"page": page})
        return json.loads(result[0].text)

    # ========== Convenience action helpers ==========

    async def click(self, page: int, ref_id: str) -> ActionResult:
        """Click an element by its ref ID."""
        return await self.page_execute(page, Action(kind="click", ref_id=ref_id))

    async def type_text(self, page: int, ref_id: str, text: str) -> ActionResult:
        """Type text into an element."""
        return await self.page_execute(page, Action(kind="type", ref_id=ref_id, text=text))

    async def fill(self, page: int, ref_id: str, text: str) -> ActionResult:
        """Fill an input field (replaces content)."""
        return await self.page_execute(page, Action(kind="fill", ref_id=ref_id, text=text))

    async def clear(self, page: int, ref_id: str) -> ActionResult:
        """Clear an input field."""
        return await self.page_execute(page, Action(kind="clear", ref_id=ref_id))

    async def select(self, page: int, ref_id: str, value: str) -> ActionResult:
        """Select an option in a select element."""
        return await self.page_execute(page, Action(kind="select", ref_id=ref_id, value=value))

    async def hover(self, page: int, ref_id: str) -> ActionResult:
        """Hover over an element."""
        return await self.page_execute(page, Action(kind="hover", ref_id=ref_id))

    async def scroll(self, page: int, by_pixels: int) -> ActionResult:
        """Scroll the page."""
        return await self.page_execute(page, Action(kind="scroll", by_pixels=by_pixels))

    async def press_key(self, page: int, key: str) -> ActionResult:
        """Press a key."""
        return await self.page_execute(page, Action(kind="press_key", key=key))

    async def submit(self, page: int, ref_id: str) -> ActionResult:
        """Submit a form."""
        return await self.page_execute(page, Action(kind="submit", ref_id=ref_id))

    async def navigate(self, page: int, url: str) -> ActionResult:
        """Navigate to a URL (action variant)."""
        return await self.page_execute(page, Action(kind="navigate", url=url))

    async def evaluate_js(self, page: int, expression: str) -> ActionResult:
        """Evaluate JavaScript in the page."""
        return await self.page_execute(page, Action(kind="evaluate_js", expression=expression))

    # ========== Resources ==========

    async def get_capabilities(self) -> EngineCapabilities:
        """Get the backend capabilities."""
        result = await self.session.read_resource("zorrow://capabilities")
        if not result.contents:
            raise ValueError("No capabilities resource returned")
        content = result.contents[0]
        if hasattr(content, "text"):
            return EngineCapabilities.model_validate_json(content.text)
        raise ValueError("Unexpected resource content format")

    # ========== Private helpers ==========

    async def _call_tool(self, name: str, arguments: dict[str, Any]) -> list[Any]:
        """Call an MCP tool."""
        if not self.session or not self.connected:
            raise RuntimeError("Not connected. Call connect() first.")
        return await self.session.call_tool(name, arguments)

    def _parse_observation(self, text: str) -> Observation:
        """Parse observation from JSON text."""
        data = json.loads(text)
        mode = data.get("mode", "semantic")
        if mode == "semantic":
            return SemanticSnapshot.model_validate(data)
        elif mode == "dom":
            return DomOutline.model_validate(data)
        elif mode == "text":
            return TextObservation.model_validate(data)
        raise ValueError(f"Unknown observation mode: {mode}")