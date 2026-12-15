# dotfiles

Cross-machine Linux configuration for **Ubuntu 24.04** and **Arch Linux**, managed with GNU `stow` and the `dot` Rust CLI.

## Layout

* `home/.zshenv` — Base environment variables (`LANG`, `EDITOR`), base `PATH`, and Debian/Ubuntu guards (`skip_global_compinit`, `DEBIAN_PREVENT_KEYBOARD_CHANGES`) so Ubuntu and Arch start from an identical Zsh baseline.
* `home/.config/zsh/toolchains.zsh` — Language and toolchain setup (Rust, Go, Node/`fnm`), sourced by `.zshenv`.
* `home/.zshrc` — Pure native Zsh (no Oh-My-Zsh): vi-mode (`edit-command-line`, text objects, `surround`), daily-cached completion, `fzf`, `zsh-autosuggestions`, Starship, and Ghostty shell integration.
* `home/.config/ghostty/config` — Ghostty terminal settings, `Ctrl+Shift+h/j/k/l` split navigation, and `Shift+Enter` multiline newline insertion.
* `home/.config/starship.toml` — Starship prompt with Gruvbox Dark palette and vi-mode indicators.
* `home/.config/nvim/` — Neovim configuration (Kickstart-based with `lazy.nvim` and Mason).
* `home/.config/paru/paru.conf` — Arch Linux `paru` AUR helper config.
* `dot/` — Rust CLI (`~/.cargo/bin/dot`) for installing packages, stowing symlinks, running modular upgrades, and checking environment health.
* `bootstrap.sh` — Minimal day-0 script for a fresh machine that installs `rustup` and builds `dot`, then hands off to `dot install`.

## Setup on a New Machine

Clone the repository and run the bootstrap script:

```bash
git clone <repo-url> ~/workspace/dotfiles
cd ~/workspace/dotfiles
./bootstrap.sh
```

`bootstrap.sh` installs minimal build prerequisites (`git`, `curl`, `stow`, C toolchain, and `rustup` if missing), builds `dot` into `~/.cargo/bin/dot`, and runs `dot install`. From there, `dot install` detects Arch vs Ubuntu 24.04, installs packages (using the Ghostty PPA and official Neovim/Starship releases on Ubuntu, or `pacman` on Arch), backs up any conflicting dotfiles before stowing `home/` into `$HOME`, sets Zsh as your login shell, and syncs Neovim plugins.

If Rust is already installed on an existing machine, you can install `dot` directly:

```bash
cargo install --path dot
dot stow
dot doctor
```

## Daily Usage & Upgrading

Once installed in `~/.cargo/bin/dot`, you can run `dot` from any directory:

```bash
dot update              # dotfiles + OS packages + standalone tools + Neovim
dot update -d           # git pull --ff-only + re-stow + rebuild dot if changed
dot update -s           # paru/pacman -Syu (Arch) or apt upgrade incl. Ghostty (Ubuntu), plus flatpak update if installed
dot update -t           # Ubuntu Neovim/Starship releases, rustup, and dot self-rebuild
dot update -n           # Lazy! sync + MasonToolsUpdateSync
dot stow                # re-stow symlinks into $HOME (backing up conflicts)
dot doctor              # verify symlinks, Ghostty config, tools, and Zsh vi-mode
```

Flags can be combined (for example, `dot update -dn`). Pass `-v` / `--verbose` (or set `RUST_LOG`) to log executed subprocess commands, and `-r <path>` / `--repo <path>` (or `DOTFILES_DIR`) to override the repository location.

## Key Shortcuts

| Context | Shortcut | Action |
| :--- | :--- | :--- |
| Ghostty | `Ctrl+Shift+h/j/k/l` | Move between terminal splits |
| Ghostty / Zsh | `Shift+Enter` or `Alt+Enter` | Insert an editable newline in a multiline command |
| Zsh (`viins`) | `Esc` | Switch to Vim normal mode (`vicmd`) |
| Zsh (`vicmd`) | `v` | Open the current (or multiline) command in Neovim |
| Zsh (`viins`) | `Right Arrow` / `Ctrl+Space` / `Ctrl+F` | Accept autosuggestion (`Right Arrow` still moves cursor mid-line) |
| Zsh (`viins`) | `Ctrl+H` / `Ctrl+W` | Delete previous word |
| Zsh (`viins`/`vicmd`) | `Ctrl+L` | Clear screen |
| Zsh (`viins`/`vicmd`) | `Ctrl+R` / `Ctrl+T` / `Alt+C` | FZF history search / file insert / directory jump |
| Zsh (`menuselect`) | Arrows or `h/j/k/l` | Navigate Tab completion menu (`Esc` cancels) |
| Neovim | `Ctrl+h/j/k/l` | Move between Neovim windows |
