# Language & toolchain environment (sourced by ~/.zshenv on every Zsh invocation).
# Keep this file output-free so non-interactive tools (LSPs, scripts) stay quiet.

typeset -U path PATH

# -- Rust --
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"

# -- Go --
# Only set GOROOT for manual /usr/local/go installs; Arch uses system /usr/bin/go.
if [[ -d "/usr/local/go" ]]; then
  export GOROOT="/usr/local/go"
fi
export GOPATH="${GOPATH:-$HOME/go}"

# -- Toolchain binaries (only existing directories are prepended) --
_toolchain_paths=(
  "$CARGO_HOME/bin"
  ${GOROOT:+"$GOROOT/bin"}
  "$GOPATH/bin"
  "$HOME/.local/share/fnm"
)
path=(${^_toolchain_paths}(N-/) $path)
unset _toolchain_paths
export PATH
