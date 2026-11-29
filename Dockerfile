# Zorrow Dockerfile — AI-Native Browser Runtime
# Multi-stage build for minimal final image

# =====================================================================
# Build stage
# =====================================================================
FROM rust:1.100-slim-bookworm AS builder

# Install build dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /build

# Copy Cargo files first for better caching
COPY Cargo.toml Cargo.lock ./
COPY crates/ ./crates/
COPY sdks/ ./sdks/

# Build release binary
RUN cargo build --release --bin zorrow

# =====================================================================
# Runtime stage — minimal, no build tools
# =====================================================================
FROM debian:bookworm-slim AS runtime

# Install only runtime dependencies (ca-certificates for HTTPS)
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -m -u 1000 -s /bin/bash zorrow
WORKDIR /home/zorrow

# Copy binary from builder
COPY --from=builder /build/target/release/zorrow /usr/local/bin/zorrow

# Create data directory for persistence
RUN mkdir -p /home/zorrow/zorrow_data && chown -R zorrow:zorrow /home/zorrow

# Switch to non-root
USER zorrow
ENV HOME=/home/zorrow
ENV ZORROW_DATA=/home/zorrow/zorrow_data

# Default command shows help
ENTRYPOINT ["zorrow"]
CMD ["--help"]

# =====================================================================
# Alternative: MCP server mode (for AI agent integration)
# =====================================================================
# To run as MCP server:
# docker run --rm -i zorrow:latest mcp
#
# To run with persistence:
# docker run --rm -i -v $(pwd)/zorrow_data:/home/zorrow/zorrow_data zorrow:latest mcp

# =====================================================================
# Build args for customization
# =====================================================================
# ARG RUST_VERSION=1.100
# ARG DEBIAN_VERSION=bookworm-slim