# Prevent Ubuntu/Debian's /etc/zsh/zshrc from calling compinit or changing
# keymaps/smkx so Ubuntu and Arch start from an identical baseline.
skip_global_compinit=1
DEBIAN_PREVENT_KEYBOARD_CHANGES=1

# Locale & editor
export LANG="en_US.UTF-8"
export LC_ALL="en_US.UTF-8"
export EDITOR="nvim"
export VISUAL="nvim"

# Base user and local-system PATH entries (only existing directories are added)
typeset -U path PATH
_base_paths=(
  "$HOME/.local/bin"
  "/usr/local/bin"
  "/usr/local/sbin"
)
path=(${^_base_paths}(N-/) $path)
unset _base_paths
export PATH

# Language & toolchain environment (Rust, Go, Node/fnm)
[[ -f "$HOME/.config/zsh/toolchains.zsh" ]] && source "$HOME/.config/zsh/toolchains.zsh"
