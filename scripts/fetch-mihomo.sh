#!/usr/bin/env bash
set -euo pipefail

# Download official mihomo (Clash Meta) core binary into src-tauri/binaries/ for Tauri Sidecar bundling.

VERSION="${MIHOMO_VERSION:-v1.19.2}"
OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Darwin)
    case "$ARCH" in
      arm64) ASSET="mihomo-darwin-arm64-${VERSION}.gz"; TARGET="aarch64-apple-darwin" ;;
      x86_64) ASSET="mihomo-darwin-amd64-${VERSION}.gz"; TARGET="x86_64-apple-darwin" ;;
      *) echo "Unsupported macOS arch: $ARCH"; exit 1 ;;
    esac
    ;;
  Linux)
    case "$ARCH" in
      aarch64|arm64) ASSET="mihomo-linux-arm64-${VERSION}.gz"; TARGET="aarch64-unknown-linux-gnu" ;;
      x86_64) ASSET="mihomo-linux-amd64-${VERSION}.gz"; TARGET="x86_64-unknown-linux-gnu" ;;
      *) echo "Unsupported Linux arch: $ARCH"; exit 1 ;;
    esac
    ;;
  *)
    echo "Please download mihomo Windows binary from https://github.com/MetaCubeX/mihomo/releases"
    exit 1
    ;;
esac

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
DEST_DIR="${SCRIPT_DIR}/../src-tauri/binaries"
mkdir -p "$DEST_DIR"

URL="https://github.com/MetaCubeX/mihomo/releases/download/${VERSION}/${ASSET}"
TMP="/tmp/${ASSET}"
echo "Downloading ${URL}..."
curl -fL "$URL" -o "$TMP"
gunzip -f "$TMP"
mv "/tmp/${ASSET%.gz}" "${DEST_DIR}/mihomo-${TARGET}"
chmod +x "${DEST_DIR}/mihomo-${TARGET}"
echo "Installed sidecar to ${DEST_DIR}/mihomo-${TARGET}"
"${DEST_DIR}/mihomo-${TARGET}" -v || true
