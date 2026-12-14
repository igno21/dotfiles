# Exit early for non-interactive shells (keeps LSPs like gopls and scripts silent/fast)
[[ -o interactive ]] || return

# ==============================================================================
# 1. SHELL OPTIONS & HISTORY
# ==============================================================================
HISTFILE="$HOME/.zsh_history"
HISTSIZE=50000
SAVEHIST=50000

setopt HIST_IGNORE_ALL_DUPS  # Drop older duplicate commands from history
setopt HIST_IGNORE_SPACE     # Skip commands starting with a space (useful for secrets)
setopt HIST_FIND_NO_DUPS     # Don't show duplicates when searching history
setopt HIST_REDUCE_BLANKS    # Strip superfluous whitespace before saving a command
setopt SHARE_HISTORY         # Share history live across open terminal sessions
setopt EXTENDED_HISTORY      # Save timestamps and execution duration in history
setopt INC_APPEND_HISTORY    # Append commands immediately instead of waiting for shell exit

setopt AUTO_CD               # Typing a directory path without 'cd' changes into it
setopt AUTO_PUSHD            # Make 'cd' push previous directories onto the dir stack (for 'cd -')
setopt PUSHD_IGNORE_DUPS     # Avoid duplicate entries in the directory stack
setopt INTERACTIVE_COMMENTS  # Allow '#' comments in interactive shell commands

# Basic colored CLI defaults (previously provided by Oh-My-Zsh)
(( $+commands[dircolors] )) && eval "$(dircolors -b)"
alias ls='ls --color=auto'
alias grep='grep --color=auto'

# ==============================================================================
# 2. TOOL MANAGERS (Interactive)
# ==============================================================================
if (( $+commands[fnm] )); then
  eval "$(fnm env --use-on-cd --shell zsh)"
fi

# ==============================================================================
# 3. COMPLETION SYSTEM (Cached once daily)
# ==============================================================================
zmodload -i zsh/complist

ZSH_CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/zsh"
[[ -d "$ZSH_CACHE_DIR" ]] || mkdir -p "$ZSH_CACHE_DIR"
_zcompdump="$ZSH_CACHE_DIR/zcompdump"

autoload -Uz compinit
() {
  local -a stale=($_zcompdump(N.mh+24))
  if [[ ! -f "$_zcompdump" ]] || (( $#stale )); then
    compinit -u -d "$_zcompdump"
  else
    compinit -C -u -d "$_zcompdump"
  fi
}
unset _zcompdump

zstyle ':completion:*' menu select
zstyle ':completion:*' matcher-list 'm:{a-zA-Z}={A-Za-z}' 'r:|[._-]=* r:|=*'
zstyle ':completion:*' list-colors "${(s.:.)LS_COLORS}"
zstyle ':completion:*' insert-tab false

# ==============================================================================
# 4. VI-MODE (Native Zsh — identical on Arch & Ubuntu)
# ==============================================================================
bindkey -v
export KEYTIMEOUT=10  # 100ms: snappy Esc without breaking arrow/Alt sequences

# Press 'v' in normal mode to edit the current (or multiline) command in $EDITOR
autoload -Uz edit-command-line
zle -N edit-command-line
bindkey -M vicmd 'v' edit-command-line

# Vim text objects: ci", di(, va[, etc. (built into Zsh)
autoload -Uz select-bracketed select-quoted
zle -N select-quoted
zle -N select-bracketed
for km in viopp visual; do
  bindkey -M "$km" -- '-' vi-up-line-or-history
  for c in {a,i}${(s..)^:-\'\"\`\|,./:;=+@}; do
    bindkey -M "$km" "$c" select-quoted
  done
  for c in {a,i}${(s..)^:-'()[]{}<>bB'}; do
    bindkey -M "$km" "$c" select-bracketed
  done
done
unset km c

# Vim surround: cs"', ds", ysiw" (built into Zsh)
autoload -Uz surround
zle -N delete-surround surround
zle -N add-surround surround
zle -N change-surround surround
bindkey -M vicmd cs change-surround
bindkey -M vicmd ds delete-surround
bindkey -M vicmd ys add-surround
bindkey -M visual S add-surround

# ==============================================================================
# 5. KEYBINDINGS (Multiline Navigation, Backspace, Menu-Select)
# ==============================================================================
# Standard forward/backward-char wrap cleanly across lines in multiline commands
# and still let zsh-autosuggestions accept at end-of-line via Right Arrow.
for seq in '^[[D' '^[OD'; do
  bindkey -M viins "$seq" backward-char
  bindkey -M vicmd "$seq" backward-char
done
for seq in '^[[C' '^[OC'; do
  bindkey -M viins "$seq" forward-char
  bindkey -M vicmd "$seq" forward-char
done
for seq in '^[[A' '^[OA'; do
  bindkey -M viins "$seq" up-line-or-history
  bindkey -M vicmd "$seq" up-line-or-history
done
for seq in '^[[B' '^[OB'; do
  bindkey -M viins "$seq" down-line-or-history
  bindkey -M vicmd "$seq" down-line-or-history
done
unset seq

# Home / End / Delete / Ctrl+Arrows
for km in viins vicmd; do
  bindkey -M "$km" '^[[H'    beginning-of-line
  bindkey -M "$km" '^[OH'    beginning-of-line
  bindkey -M "$km" '^[[F'    end-of-line
  bindkey -M "$km" '^[OF'    end-of-line
  bindkey -M "$km" '^[[3~'   delete-char
  bindkey -M "$km" '^[[1;5D' backward-word
  bindkey -M "$km" '^[[1;5C' forward-word
done
unset km

# Backspace across insert-start & newlines; word delete; clear screen
bindkey -M viins '^?' backward-delete-char
bindkey -M viins '^H' backward-kill-word
bindkey -M viins '^W' backward-kill-word
bindkey -M viins '^L' clear-screen
bindkey -M vicmd '^L' clear-screen

# Alt+Enter (and Shift+Enter via Ghostty) inserts an editable newline in-buffer
_insert_newline() { LBUFFER+=$'\n'; }
zle -N _insert_newline
bindkey -M viins '^[^M' _insert_newline
bindkey -M viins '^[^J' _insert_newline

# Arrow & Vim navigation inside Tab completion menu
bindkey -M menuselect '^[[A' up-line-or-history
bindkey -M menuselect '^[OA' up-line-or-history
bindkey -M menuselect '^[[B' down-line-or-history
bindkey -M menuselect '^[OB' down-line-or-history
bindkey -M menuselect '^[[C' forward-char
bindkey -M menuselect '^[OC' forward-char
bindkey -M menuselect '^[[D' backward-char
bindkey -M menuselect '^[OD' backward-char
bindkey -M menuselect 'k'    up-line-or-history
bindkey -M menuselect 'j'    down-line-or-history
bindkey -M menuselect 'l'    forward-char
bindkey -M menuselect 'h'    backward-char
bindkey -M menuselect '^['   send-break

# ==============================================================================
# 6. FZF (Ubuntu & Arch compatible; keeps **<Tab> completion & Ctrl+R/T/Alt+C)
# ==============================================================================
export FZF_DEFAULT_OPTS="--height 40% --layout=reverse --border --inline-info"

if (( $+commands[fzf] )) && _fzf_init="$(fzf --zsh 2>/dev/null)" && [[ -n "$_fzf_init" ]]; then
  eval "$_fzf_init"
elif [[ -f /usr/share/doc/fzf/examples/key-bindings.zsh ]]; then
  source /usr/share/doc/fzf/examples/key-bindings.zsh
  [[ -f /usr/share/doc/fzf/examples/completion.zsh ]] && source /usr/share/doc/fzf/examples/completion.zsh
elif [[ -f /usr/share/fzf/key-bindings.zsh ]]; then
  source /usr/share/fzf/key-bindings.zsh
  [[ -f /usr/share/fzf/completion.zsh ]] && source /usr/share/fzf/completion.zsh
elif [[ -f "$HOME/.fzf.zsh" ]]; then
  source "$HOME/.fzf.zsh"
fi
unset _fzf_init

if (( ! $+widgets[fzf-history-widget] )); then
  bindkey -M viins '^R' history-incremental-search-backward
  bindkey -M vicmd '^R' history-incremental-search-backward
fi

# ==============================================================================
# 7. AUTOSUGGESTIONS (Loaded after keybindings & FZF so widgets wrap cleanly)
# ==============================================================================
ZSH_AUTOSUGGEST_HIGHLIGHT_STYLE='fg=244'
ZSH_AUTOSUGGEST_STRATEGY=(history)
ZSH_AUTOSUGGEST_USE_ASYNC=1

for _as_path in \
  /usr/share/zsh-autosuggestions/zsh-autosuggestions.zsh \
  /usr/share/zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh \
  "$HOME/.zsh/zsh-autosuggestions/zsh-autosuggestions.zsh"; do
  if [[ -f "$_as_path" ]]; then
    source "$_as_path"
    break
  fi
done
unset _as_path

if (( $+widgets[autosuggest-accept] )); then
  bindkey -M viins '^ ' autosuggest-accept
  bindkey -M viins '^F' autosuggest-accept
fi

# ==============================================================================
# 8. PROMPT (Starship) & GHOSTTY SHELL INTEGRATION
# ==============================================================================
if (( $+commands[starship] )); then
  eval "$(starship init zsh)"
fi

# Re-source Ghostty shell integration so `exec zsh` / subshells keep OSC 133,
# CWD reporting, and vi-mode cursor shape switching working.
if [[ -n "${GHOSTTY_RESOURCES_DIR:-}" && -f "$GHOSTTY_RESOURCES_DIR/shell-integration/zsh/ghostty-integration" ]]; then
  source "$GHOSTTY_RESOURCES_DIR/shell-integration/zsh/ghostty-integration"
fi
