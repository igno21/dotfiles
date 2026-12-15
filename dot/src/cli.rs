use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "dot", version, about = "Manage dotfiles across Ubuntu and Arch")]
pub struct Cli {
    /// Override path to the dotfiles repository (defaults to DOTFILES_DIR or install path)
    #[arg(short = 'r', long = "repo", global = true)]
    pub repo: Option<PathBuf>,

    /// Enable debug logging, including executed subprocess commands
    #[arg(short = 'v', long = "verbose", global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Bootstrap a fresh Ubuntu 24.04 or Arch Linux machine
    Install,
    /// Symlink dotfiles into $HOME (backs up conflicting unmanaged files)
    Stow,
    /// Upgrade dotfiles, OS packages, standalone tools, and Neovim
    Update(UpdateArgs),
    /// Verify symlinks, Ghostty config, installed tools, and Zsh vi-mode keymaps
    Doctor,
}

#[derive(Debug, Args, Default, Clone, Copy)]
pub struct UpdateArgs {
    /// Run all upgrade steps (default when no flags are provided)
    #[arg(short = 'a', long = "all")]
    pub all: bool,

    /// Pull latest dotfiles and re-stow symlinks
    #[arg(short = 'd', long = "dotfiles")]
    pub dotfiles: bool,

    /// Upgrade OS packages (paru/pacman on Arch; apt incl. Ghostty on Ubuntu) and Flatpak if installed
    #[arg(short = 's', long = "system")]
    pub system: bool,

    /// Upgrade standalone binaries/toolchains (Ubuntu nvim/starship, rustup, dot CLI)
    #[arg(short = 't', long = "tools")]
    pub tools: bool,

    /// Sync Neovim Lazy plugins and Mason LSP/formatter tools
    #[arg(short = 'n', long = "nvim")]
    pub nvim: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdatePlan {
    pub dotfiles: bool,
    pub system: bool,
    pub tools: bool,
    pub nvim: bool,
}

impl UpdateArgs {
    pub fn resolve(self) -> UpdatePlan {
        let none_selected = !self.dotfiles && !self.system && !self.tools && !self.nvim;
        if self.all || none_selected {
            UpdatePlan {
                dotfiles: true,
                system: true,
                tools: true,
                nvim: true,
            }
        } else {
            UpdatePlan {
                dotfiles: self.dotfiles,
                system: self.system,
                tools: self.tools,
                nvim: self.nvim,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_plan_defaults_to_all() {
        assert_eq!(
            UpdateArgs::default().resolve(),
            UpdatePlan {
                dotfiles: true,
                system: true,
                tools: true,
                nvim: true,
            }
        );
    }

    #[test]
    fn update_plan_respects_individual_flags() {
        let args = UpdateArgs {
            dotfiles: true,
            nvim: true,
            ..Default::default()
        };
        assert_eq!(
            args.resolve(),
            UpdatePlan {
                dotfiles: true,
                system: false,
                tools: false,
                nvim: true,
            }
        );
    }

    #[test]
    fn update_plan_all_overrides_subset() {
        let args = UpdateArgs {
            all: true,
            dotfiles: true,
            ..Default::default()
        };
        assert_eq!(
            args.resolve(),
            UpdatePlan {
                dotfiles: true,
                system: true,
                tools: true,
                nvim: true,
            }
        );
    }
}
