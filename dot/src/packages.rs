use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use crate::distro::Distro;
use crate::runner;
use crate::stow;

const ARCH_PACKAGES: &[&str] = &[
    "base-devel",
    "curl",
    "fd",
    "fzf",
    "ghostty",
    "git",
    "neovim",
    "ripgrep",
    "starship",
    "stow",
    "unzip",
    "wl-clipboard",
    "zsh",
    "zsh-autosuggestions",
];

const UBUNTU_PACKAGES: &[&str] = &[
    "build-essential",
    "curl",
    "fd-find",
    "fzf",
    "git",
    "ripgrep",
    "software-properties-common",
    "stow",
    "unzip",
    "wl-clipboard",
    "zsh",
    "zsh-autosuggestions",
];

pub fn install_packages(distro: Distro) -> Result<()> {
    match distro {
        Distro::Arch => {
            tracing::info!("installing Arch packages");
            let mut args = vec!["pacman", "-Syu", "--needed", "--noconfirm"];
            args.extend_from_slice(ARCH_PACKAGES);
            runner::run("sudo", &args)?;
            tracing::info!("Arch packages installed");
        }
        Distro::Ubuntu => {
            tracing::info!("updating apt and installing Ubuntu packages");
            runner::run("sudo", &["apt-get", "update"])?;
            let mut args = vec!["apt-get", "install", "-y"];
            args.extend_from_slice(UBUNTU_PACKAGES);
            runner::run("sudo", &args)?;

            if !runner::command_exists("ghostty") {
                tracing::info!("adding Ghostty PPA (ppa:mkasberg/ghostty) and installing Ghostty");
                runner::run("sudo", &["add-apt-repository", "-y", "ppa:mkasberg/ghostty"])?;
                runner::run("sudo", &["apt-get", "update"])?;
                runner::run("sudo", &["apt-get", "install", "-y", "ghostty"])?;
            } else {
                tracing::info!("Ghostty already installed");
            }

            install_or_update_nvim_ubuntu()?;
            install_or_update_starship_ubuntu()?;
        }
    }
    Ok(())
}

pub fn set_default_shell() -> Result<()> {
    let Some(zsh_path) = runner::which("zsh") else {
        bail!("zsh is not installed");
    };
    let zsh_str = zsh_path.to_string_lossy();
    let current = env::var("SHELL").unwrap_or_default();

    if current != zsh_str.as_ref() {
        tracing::info!(shell = %zsh_str, "setting default shell");
        runner::run("chsh", &["-s", &zsh_str])?;
        tracing::info!("default shell updated (re-login to take effect)");
    } else {
        tracing::info!(shell = %zsh_str, "default shell already configured");
    }
    Ok(())
}

pub fn upgrade_dotfiles(repo_root: &Path) -> Result<()> {
    tracing::info!("updating dotfiles repository");
    let repo_str = repo_root.to_string_lossy();
    let status = runner::capture("git", &["-C", &repo_str, "status", "--porcelain"])?;

    if !status.stdout.is_empty() {
        tracing::warn!(
            repo = %repo_root.display(),
            "working tree has uncommitted changes; skipping git pull"
        );
    } else {
        runner::run("git", &["-C", &repo_str, "pull", "--ff-only"])?;
    }

    stow::stow_dotfiles(repo_root)?;
    rebuild_self_if_stale(repo_root)?;
    Ok(())
}

pub fn upgrade_system(distro: Distro) -> Result<()> {
    match distro {
        Distro::Arch => {
            if runner::command_exists("paru") {
                tracing::info!("upgrading Arch and AUR packages via paru");
                runner::run("paru", &["-Syu"])?;
            } else {
                tracing::info!("upgrading Arch packages via pacman");
                runner::run("sudo", &["pacman", "-Syu"])?;
            }
        }
        Distro::Ubuntu => {
            tracing::info!("upgrading Ubuntu packages via apt");
            runner::run("sudo", &["apt-get", "update"])?;
            runner::run("sudo", &["apt-get", "upgrade", "-y"])?;
        }
    }

    if runner::command_exists("flatpak") {
        tracing::info!("upgrading Flatpak runtimes and apps");
        runner::run("flatpak", &["update", "-y"])?;
    }

    tracing::info!("system packages upgraded");
    Ok(())
}

pub fn upgrade_tools(distro: Distro, repo_root: &Path) -> Result<()> {
    match distro {
        Distro::Arch => {
            // Arch ships rolling-release neovim, starship, ghostty, fzf, and
            // zsh-autosuggestions directly in pacman, so `dot update --system`
            // already keeps them current. Cross-distro user toolchains below
            // still run on both distros.
        }
        Distro::Ubuntu => {
            install_or_update_nvim_ubuntu()?;
            install_or_update_starship_ubuntu()?;
        }
    }

    if runner::command_exists("rustup") {
        tracing::info!("updating Rust toolchains via rustup");
        runner::run("rustup", &["update"])?;
        tracing::info!("Rust toolchains updated");
    }

    rebuild_self_if_stale(repo_root)?;
    Ok(())
}

pub fn sync_nvim_plugins(repo_root: &Path) -> Result<()> {
    if !runner::command_exists("nvim") {
        tracing::warn!("nvim not found; skipping Neovim plugin sync");
        return Ok(());
    }

    tracing::info!("syncing Neovim plugins (Lazy) and LSP tools (Mason)");
    runner::run("nvim", &["--headless", "+Lazy! sync", "+qa"])?;
    if let Err(e) = runner::run("nvim", &["--headless", "+MasonToolsUpdateSync", "+qa"]) {
        tracing::warn!(error = %e, "Mason sync skipped or incomplete");
    }
    tracing::info!("Neovim plugins and tools synced");

    let repo_str = repo_root.to_string_lossy();
    let diff = runner::capture(
        "git",
        &[
            "-C",
            &repo_str,
            "diff",
            "--quiet",
            "--",
            "home/.config/nvim/lazy-lock.json",
        ],
    );
    if let Ok(out) = diff
        && !out.status.success()
    {
        tracing::warn!("home/.config/nvim/lazy-lock.json changed; review and commit if desired");
    }
    Ok(())
}

/// Ubuntu 24.04 apt ships Neovim 0.9.x, which is too old for this config.
/// Installs/updates the official GitHub release cleanly under /usr/local/opt/nvim.
fn install_or_update_nvim_ubuntu() -> Result<()> {
    let arch = match env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "arm64",
        other => bail!("unsupported architecture for Neovim release: {other}"),
    };

    let url = format!(
        "https://github.com/neovim/neovim/releases/latest/download/nvim-linux-{arch}.tar.gz"
    );
    let tmp_dir = make_temp_dir("dot-nvim")?;
    let archive = tmp_dir.join("nvim.tar.gz");
    let extracted = tmp_dir.join(format!("nvim-linux-{arch}"));

    let result = (|| -> Result<()> {
        tracing::info!(arch, "downloading latest Neovim release");
        runner::run("curl", &["-fsSL", &url, "-o", &archive.to_string_lossy()])?;
        runner::run(
            "tar",
            &[
                "-xzf",
                &archive.to_string_lossy(),
                "-C",
                &tmp_dir.to_string_lossy(),
            ],
        )?;

        runner::run("sudo", &["mkdir", "-p", "/usr/local/opt", "/usr/local/bin"])?;
        runner::run("sudo", &["rm", "-rf", "/usr/local/opt/nvim"])?;
        runner::run(
            "sudo",
            &["mv", &extracted.to_string_lossy(), "/usr/local/opt/nvim"],
        )?;
        runner::run(
            "sudo",
            &["ln", "-sfn", "/usr/local/opt/nvim/bin/nvim", "/usr/local/bin/nvim"],
        )?;

        if let Ok(out) = runner::capture("/usr/local/bin/nvim", &["--version"]) {
            let first_line = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("installed")
                .to_string();
            tracing::info!(version = %first_line, "Neovim ready");
        }
        Ok(())
    })();

    let _ = fs::remove_dir_all(&tmp_dir);
    result
}

fn install_or_update_starship_ubuntu() -> Result<()> {
    let tmp_dir = make_temp_dir("dot-starship")?;
    let script = tmp_dir.join("install.sh");

    let result = (|| -> Result<()> {
        tracing::info!("installing or updating Starship to /usr/local/bin");
        runner::run(
            "curl",
            &[
                "-fsSL",
                "https://starship.rs/install.sh",
                "-o",
                &script.to_string_lossy(),
            ],
        )?;
        runner::run(
            "sh",
            &[&script.to_string_lossy(), "-y", "-b", "/usr/local/bin"],
        )?;
        tracing::info!("Starship updated");
        Ok(())
    })();

    let _ = fs::remove_dir_all(&tmp_dir);
    result
}

fn rebuild_self_if_stale(repo_root: &Path) -> Result<()> {
    let crate_dir = repo_root.join("dot");
    if !crate_dir.join("Cargo.toml").is_file() || !runner::command_exists("cargo") {
        return Ok(());
    }

    let Ok(exe) = env::current_exe() else {
        return Ok(());
    };
    let Ok(exe_mtime) = fs::metadata(&exe).and_then(|m| m.modified()) else {
        return Ok(());
    };

    if latest_source_mtime(&crate_dir)? > exe_mtime {
        tracing::info!("dot CLI sources changed; rebuilding and reinstalling");
        runner::run_in(repo_root, "cargo", &["install", "--path", "dot"])?;
        tracing::info!("dot CLI updated");
    }
    Ok(())
}

/// Returns the newest modification timestamp across Cargo manifests and all files under `src/`.
fn latest_source_mtime(crate_dir: &Path) -> Result<SystemTime> {
    let mut newest = UNIX_EPOCH;
    for manifest in ["Cargo.toml", "Cargo.lock"] {
        let path = crate_dir.join(manifest);
        if let Ok(mtime) = fs::metadata(&path).and_then(|m| m.modified()) {
            newest = newest.max(mtime);
        }
    }

    let src_dir = crate_dir.join("src");
    if src_dir.is_dir() {
        newest = newest.max(max_mtime_recursive(&src_dir)?);
    }
    Ok(newest)
}

/// Recursively finds the newest file modification timestamp under `dir`.
fn max_mtime_recursive(dir: &Path) -> Result<SystemTime> {
    let mut newest = UNIX_EPOCH;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = entry.metadata()?;
        if meta.is_dir() {
            newest = newest.max(max_mtime_recursive(&path)?);
        } else if let Ok(mtime) = meta.modified() {
            newest = newest.max(mtime);
        }
    }
    Ok(newest)
}

fn make_temp_dir(prefix: &str) -> Result<PathBuf> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = env::temp_dir().join(format!("{prefix}-{}-{stamp}", std::process::id()));
    fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    Ok(dir)
}
