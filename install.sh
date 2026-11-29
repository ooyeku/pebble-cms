#!/bin/sh
# Pebble installer: downloads the latest (or a given) release binary from
# GitHub, verifies its SHA-256 checksum, and installs it.
#
#   curl -fsSL https://raw.githubusercontent.com/ooyeku/pebble-cms/master/install.sh | sh
#
# Environment variables:
#   PEBBLE_VERSION      release tag to install, e.g. v1.2.1 (default: latest)
#   PEBBLE_INSTALL_DIR  where to put the binary (default: ~/.local/bin)

set -eu

REPO="ooyeku/pebble-cms"
VERSION="${PEBBLE_VERSION:-latest}"
INSTALL_DIR="${PEBBLE_INSTALL_DIR:-$HOME/.local/bin}"

say() { printf '%s\n' "pebble-install: $*"; }
die() { say "error: $*" >&2; exit 1; }

need() { command -v "$1" >/dev/null 2>&1 || die "'$1' is required but not installed"; }

case "$(uname -s)" in
  Linux) os="linux" ;;
  Darwin) os="darwin" ;;
  *) die "unsupported OS: $(uname -s). Build from source with: cargo install pebble-cms" ;;
esac

case "$(uname -m)" in
  x86_64 | amd64) arch="amd64" ;;
  aarch64 | arm64) arch="arm64" ;;
  *) die "unsupported architecture: $(uname -m). Build from source with: cargo install pebble-cms" ;;
esac

asset="pebble-${os}-${arch}"

if [ "$VERSION" = "latest" ]; then
  base="https://github.com/${REPO}/releases/latest/download"
else
  base="https://github.com/${REPO}/releases/download/${VERSION}"
fi

if command -v curl >/dev/null 2>&1; then
  fetch() { curl -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -qO "$2" "$1"; }
else
  die "'curl' or 'wget' is required"
fi

if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
  die "'sha256sum' or 'shasum' is required to verify the download"
fi

need uname
need mktemp

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM

say "downloading ${asset} (${VERSION})"
fetch "${base}/${asset}" "${tmp}/pebble" || die "download failed: ${base}/${asset}"
fetch "${base}/${asset}.sha256" "${tmp}/pebble.sha256" || die "checksum download failed"

expected="$(cut -d' ' -f1 "${tmp}/pebble.sha256")"
actual="$(sha256 "${tmp}/pebble")"
[ "$expected" = "$actual" ] || die "checksum mismatch (expected ${expected}, got ${actual})"
say "checksum verified"

mkdir -p "$INSTALL_DIR"
chmod +x "${tmp}/pebble"
mv "${tmp}/pebble" "${INSTALL_DIR}/pebble"
say "installed to ${INSTALL_DIR}/pebble"

case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *) say "note: ${INSTALL_DIR} is not on your PATH. Add it with:"
     say "  export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac

"${INSTALL_DIR}/pebble" --version || true
