"""Zorrow protocol types for Python SDK."""

from dataclasses import dataclass
from typing import Any, Optional, Literal, Union
from pydantic import BaseModel, Field


class PageId(BaseModel):
    id: int


class NavigationOutcome(BaseModel):
    url: str
    final_url: Optional[str] = None
    status: Optional[int] = None
    redirected: bool = False
    bytes_received: int = 0
    content_type: Optional[str] = None


class ActionResult(BaseModel):
    ok: bool
    verification: Literal["performed", "verified", "unsupported", "failed"]
    detail: Optional[str] = None
    ref_id: Optional[str] = None


# Observation types
class SnapshotStats(BaseModel):
    headings: int = 0
    links: int = 0
    images: int = 0
    forms: int = 0
    fields: int = 0
    controls: int = 0
    text_bytes: int = 0


class HeadingRef(BaseModel):
    id: str
    level: int
    text: str


class LinkRef(BaseModel):
    id: str
    href: str
    text: str


class ImageRef(BaseModel):
    id: str
    src: Optional[str] = None
    alt: Optional[str] = None


class FieldRef(BaseModel):
    id: str
    name: Optional[str] = None
    kind: Optional[str] = None
    label: Optional[str] = None
    required: bool = False
    value: Optional[str] = None


class FormRef(BaseModel):
    id: str
    method: Optional[str] = None
    action: Optional[str] = None
    fields: list[FieldRef] = []


class ControlRef(BaseModel):
    id: str
    role: str
    tag: str
    name: Optional[str] = None


class SemanticSnapshot(BaseModel):
    mode: Literal["semantic"] = "semantic"
    url: str
    revision: int
    title: Optional[str] = None
    stats: SnapshotStats = Field(default_factory=SnapshotStats)
    headings: list[HeadingRef] = []
    links: list[LinkRef] = []
    images: list[ImageRef] = []
    forms: list[FormRef] = []
    controls: list[ControlRef] = []
    text: Optional[str] = None


class DomNode(BaseModel):
    id: str
    depth: int
    tag: str
    node_id_attr: Optional[str] = None
    class_: Optional[str] = Field(None, alias="class")
    text: Optional[str] = None


class DomOutline(BaseModel):
    mode: Literal["dom"] = "dom"
    url: str
    revision: int
    nodes: list[DomNode] = []


class TextObservation(BaseModel):
    mode: Literal["text"] = "text"
    url: str
    revision: int
    text: str


Observation = Union[SemanticSnapshot, DomOutline, TextObservation]


# Action types
class Action(BaseModel):
    kind: str
    ref_id: Optional[str] = None
    text: Optional[str] = None
    value: Optional[str] = None
    by_pixels: Optional[int] = None
    key: Optional[str] = None
    url: Optional[str] = None
    full_page: Optional[bool] = None
    expression: Optional[str] = None
    path: Optional[str] = None


class EngineCapabilities(BaseModel):
    backend_id: str
    backend_version: str
    javascript: Literal["none", "partial", "full"]
    css: Literal["none", "partial", "full"]
    layout: Literal["none", "partial", "full"]
    rendering: Literal["none", "partial", "full"]
    storage: Literal["none", "partial", "full"]
    network: Literal["none", "partial", "full"]
    screenshots: bool
    downloads: bool
    js_evaluation: bool
    form_interaction: bool
    observation_modes: list[str]
    notes: list[str]