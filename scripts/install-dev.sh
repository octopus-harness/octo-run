#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${DEST_DIR:-/usr/local/bin}"

echo "==> Building octo-run release binaries..."
cd "$REPO_ROOT"
cargo build --release

RUN_BIN="$REPO_ROOT/target/release/run"
OCTO_RUN_BIN="$REPO_ROOT/target/release/octo-run"

if [[ ! -f "$RUN_BIN" ]]; then
    echo "Error: Release binary not found at $RUN_BIN" >&2
    exit 1
fi

echo "==> Ensuring target directory exists: $BIN_DIR"
if [[ ! -d "$BIN_DIR" ]]; then
    if [[ -w "$(dirname "$BIN_DIR")" ]]; then
        mkdir -p "$BIN_DIR"
    else
        echo "Elevating permissions with sudo to create $BIN_DIR..."
        sudo mkdir -p "$BIN_DIR"
    fi
fi

echo "==> Symlinking binaries to $BIN_DIR..."
if [[ -w "$BIN_DIR" ]]; then
    ln -sf "$RUN_BIN" "$BIN_DIR/run"
    if [[ -f "$OCTO_RUN_BIN" ]]; then
        ln -sf "$OCTO_RUN_BIN" "$BIN_DIR/octo-run"
    fi
else
    echo "Elevating permissions with sudo to link binaries into $BIN_DIR..."
    sudo ln -sf "$RUN_BIN" "$BIN_DIR/run"
    if [[ -f "$OCTO_RUN_BIN" ]]; then
        sudo ln -sf "$OCTO_RUN_BIN" "$BIN_DIR/octo-run"
    fi
fi

echo "==> Symlinks installed successfully:"
ls -l "$BIN_DIR/run"
if [[ -f "$OCTO_RUN_BIN" ]]; then
    ls -l "$BIN_DIR/octo-run"
fi

echo ""
echo "You can now run 'run' or 'octo-run' from anywhere!"
