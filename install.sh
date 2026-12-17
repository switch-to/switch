#!/bin/sh
set -e

REPO="switch-to/switch"
BINARY="switch"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"

main() {
    OS="$(uname -s)"
    ARCH="$(uname -m)"

    case "$OS" in
        Linux)  ;;
        *)      echo "Error: unsupported OS: $OS (only Linux is supported by this script)"; exit 1 ;;
    esac

    case "$ARCH" in
        x86_64|amd64)   TARGET="x86_64-unknown-linux-musl" ;;
        aarch64|arm64)  TARGET="aarch64-unknown-linux-gnu" ;;
        *)              echo "Error: unsupported architecture: $ARCH"; exit 1 ;;
    esac

    if [ -n "$1" ]; then
        VERSION="$1"
    else
        VERSION="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" | grep '"tag_name"' | sed 's/.*"v\(.*\)".*/\1/')"
    fi

    if [ -z "$VERSION" ]; then
        echo "Error: failed to detect latest version"
        exit 1
    fi

    ARCHIVE="switch-${VERSION}-${TARGET}.tar.gz"
    URL="https://github.com/$REPO/releases/download/v${VERSION}/${ARCHIVE}"

    TMPDIR="$(mktemp -d)"
    trap 'rm -rf "$TMPDIR"' EXIT

    echo "Downloading switch v${VERSION} for ${TARGET}..."
    curl -fsSL "$URL" -o "$TMPDIR/$ARCHIVE"

    tar xzf "$TMPDIR/$ARCHIVE" -C "$TMPDIR"

    if [ -w "$INSTALL_DIR" ]; then
        cp "$TMPDIR/switch-${VERSION}-${TARGET}/switch" "$INSTALL_DIR/$BINARY"
    else
        echo "Installing to $INSTALL_DIR (requires sudo)..."
        sudo cp "$TMPDIR/switch-${VERSION}-${TARGET}/switch" "$INSTALL_DIR/$BINARY"
    fi

    chmod +x "$INSTALL_DIR/$BINARY"

    echo "switch v${VERSION} installed to $INSTALL_DIR/$BINARY"
}

main "$@"
