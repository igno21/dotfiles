#!/usr/bin/env bash
set -euo pipefail

# Day-0 bootstrap for a fresh Ubuntu 24.04 or Arch Linux machine.
# Installs only the prerequisites needed to build the `dot` CLI, then hands off
# to `dot install` for packages, symlinks, default shell, and Neovim plugins.

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ ! -r /etc/os-release ]]; then
  echo "error: cannot detect OS (/etc/os-release not readable)" >&2
  exit 1
fi

# shellcheck disable=SC1091
source /etc/os-release
DISTRO_ID="${ID:-}"
DISTRO_LIKE="${ID_LIKE:-}"

if [[ "$DISTRO_ID" =~ ^(arch|endeavouros|cachyos)$ || " $DISTRO_LIKE " == *" arch "* ]]; then
  sudo pacman -Syu --needed --noconfirm base-devel curl git stow
elif [[ "$DISTRO_ID" =~ ^(ubuntu|debian|pop)$ || " $DISTRO_LIKE " == *" ubuntu "* || " $DISTRO_LIKE " == *" debian "* ]]; then
  sudo apt-get update
  sudo apt-get install -y build-essential curl git stow
else
  echo "error: unsupported distro (ID='${DISTRO_ID}', ID_LIKE='${DISTRO_LIKE}')" >&2
  exit 1
fi

CARGO_BIN="${CARGO_HOME:-$HOME/.cargo}/bin"
export PATH="$CARGO_BIN:$PATH"
if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --no-modify-path
fi

cargo install --path "$REPO_DIR/dot"
exec "$CARGO_BIN/dot" install --repo "$REPO_DIR"
