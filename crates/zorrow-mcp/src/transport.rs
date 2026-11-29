//! Transport abstraction for MCP server.

use tokio::io::{AsyncRead, AsyncWrite};

/// Transport trait for MCP communication.
pub trait Transport: AsyncRead + AsyncWrite + Unpin + Send + 'static {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send + 'static> Transport for T {}
