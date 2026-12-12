#!/bin/sh
# One-line install: curl -fsSL https://raw.githubusercontent.com/zelvior/zorrow/main/scripts/install.sh | sh
# Downloads the newest release binary for your platform (prefers the static
# musl build on Linux so it runs on ancient glibc) into ~/.local/bin/zorrow.
set -eu

VERSION="${ZORROW_VERSION:-latest}"
API="https://api.github.com/repos/zelvior/zorrow"
REPO="https://github.com/zelvior/zorrow"

case "$(uname -s)" in
  Linux)
    OS=linux
    case "$(uname -m)" in
      x86_64) ARCH=x86_64 ;;
      i686|i386) ARCH=i686 ;;
      aarch64|arm64) ARCH=aarch64 ;;
      *) echo "unsupported arch: $(uname -m)" >&2; exit 1 ;;
    esac
    TARGET="${ARCH}-unknown-linux-musl"
    EXT=tar.gz
    BIN=zorrow
    ;;
  Darwin)
    OS=darwin
    case "$(uname -m)" in
      x86_64) ARCH=x86_64 ;;
      arm64) ARCH=aarch64 ;;
      *) echo "unsupported arch: $(uname -m)" >&2; exit 1 ;;
    esac
    TARGET="${ARCH}-apple-darwin"
    EXT=tar.gz
    BIN=zorrow
    ;;
  MINGW*|MSYS*|CYGWIN*)
    echo "Windows: use install.ps1 instead" >&2; exit 1 ;;
  *) echo "unsupported OS: $(uname -s)" >&2; exit 1 ;;
esac

if [ "$VERSION" = "latest" ]; then
  VERSION=$(curl -fsSL "${API}/releases/latest" | sed -n 's/.*"tag_name": *"v\{0,1\}\([0-9][^"]*\)".*/\1/p' | head -1)
fi

URL="${REPO}/releases/download/v${VERSION}/zorrow-${VERSION}-${TARGET}.${EXT}"
echo "Installing zorrow v${VERSION} (${TARGET}) ..."
TMP=$(mktemp)
curl -fsSL -o "$TMP" "$URL"

DEST="${ZORROW_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$DEST"
case "$EXT" in
  tar.gz) tar -xzf "$TMP" -C "$DEST" ;;
  zip) unzip -o "$TMP" -d "$DEST" >/dev/null ;;
esac
chmod +x "$DEST/$BIN"
rm -f "$TMP"
echo "Installed $DEST/$BIN"
command -v "$BIN" >/dev/null 2>&1 && echo "Try: $BIN info" || echo "Add $DEST to PATH, then: $BIN info"
