#!/usr/bin/env sh
# botness one-liner installer (Linux x86_64 static musl binaries)
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/mikan-919/botness/main/scripts/install.sh | sh
set -eu

REPO="${BOTNESS_REPO:-mikan-919/botness}"
INSTALL_DIR="${BOTNESS_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${BOTNESS_VERSION:-latest}"

os="$(uname -s)"
arch="$(uname -m)"

case "$os" in
  Linux) ;;
  Darwin)
    echo "botness prebuilt binaries are currently published for Linux x86_64." >&2
    echo "On macOS, build from source with Rust (see README.md) or run inside Linux/Colima." >&2
    exit 1
    ;;
  *)
    echo "Unsupported OS: $os" >&2
    exit 1
    ;;
esac

case "$arch" in
  x86_64|amd64) target="x86_64-linux" ;;
  *)
    echo "Unsupported architecture: $arch (prebuilt release is x86_64-linux)" >&2
    exit 1
    ;;
esac

archive="botness-${target}.tar.gz"
if [ "$VERSION" = "latest" ]; then
  url="https://github.com/${REPO}/releases/latest/download/${archive}"
else
  url="https://github.com/${REPO}/releases/download/${VERSION}/${archive}"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading ${url}..."
curl -fsSL "$url" -o "${tmp}/${archive}"
tar -xzf "${tmp}/${archive}" -C "$tmp"

mkdir -p "$INSTALL_DIR"
for bin in botnessd botness botness-runner; do
  install -m 0755 "${tmp}/botness-${target}/${bin}" "${INSTALL_DIR}/${bin}"
done

echo ""
echo "Installed botnessd, botness, and botness-runner to ${INSTALL_DIR}"
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    echo ""
    echo "Add ${INSTALL_DIR} to your PATH:"
    echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
    ;;
esac
echo ""
echo "Next steps:"
echo "  1. Run 'botness doctor' to verify Docker and configuration"
echo "  2. Start the daemon with 'botnessd'"
