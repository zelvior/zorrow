"""
Zorrow Python SDK — AI agent browser runtime via MCP.

Usage:
    import asyncio
    from zorrow_sdk import ZorrowClient

    async def main():
        client = ZorrowClient()
        await client.connect()

        page = await client.page.open("https://example.com")
        observation = await client.page.observe(page.id, mode="semantic")
        await client.page.click(page.id, observation.headings[0].id)

    asyncio.run(main())
"""

from .client import ZorrowClient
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

__all__ = [
    "ZorrowClient",
    "PageId",
    "NavigationOutcome",
    "ActionResult",
    "Observation",
    "SemanticSnapshot",
    "DomOutline",
    "TextObservation",
    "Action",
    "EngineCapabilities",
]

__version__ = "0.1.0"