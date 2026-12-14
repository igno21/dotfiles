use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use crate::runner;

pub fn home_dir() -> Result<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .context("HOME environment variable is not set")
}

pub fn resolve_repo_root(explicit: Option<&Path>) -> Result<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(p) = explicit {
        candidates.push(p.to_path_buf());
    }
    if let Some(env_dir) = env::var_os("DOTFILES_DIR") {
        candidates.push(PathBuf::from(env_dir));
    }
    if let Some(manifest_dir) = option_env!("CARGO_MANIFEST_DIR")
        && let Some(parent) = Path::new(manifest_dir).parent()
    {
        candidates.push(parent.to_path_buf());
    }
    if let Ok(home) = home_dir() {
        candidates.push(home.join("workspace/dotfiles"));
        candidates.push(home.join("dotfiles"));
    }

    for candidate in &candidates {
        if candidate.join("home").is_dir() {
            return fs::canonicalize(candidate)
                .with_context(|| format!("failed to canonicalize {}", candidate.display()));
        }
    }

    bail!(
        "could not locate dotfiles repository (pass --repo or set DOTFILES_DIR); checked: {}",
        candidates
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// Returns true when `target` exists and resolves inside `repo_home`.
/// Works for both direct file symlinks and stow's tree-folded directory symlinks.
pub fn is_managed_by_repo(target: &Path, repo_home: &Path) -> bool {
    let Ok(canonical_home) = fs::canonicalize(repo_home) else {
        return false;
    };
    let Ok(canonical_target) = fs::canonicalize(target) else {
        return false;
    };
    canonical_target.starts_with(&canonical_home)
}

pub fn backup_conflicts(repo_home: &Path, home: &Path, stamp: &str) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    collect_files(repo_home, &mut files)?;

    let mut backed_up = Vec::new();
    for src in files {
        let rel = src.strip_prefix(repo_home)?;
        let target = home.join(rel);

        if is_managed_by_repo(&target, repo_home) {
            continue;
        }

        // Only back up existing unmanaged non-symlink files (broken/foreign symlinks
        // are left for stow to report or replace cleanly).
        if let Ok(meta) = fs::symlink_metadata(&target)
            && !meta.file_type().is_symlink()
        {
            let backup = PathBuf::from(format!("{}.bak.{stamp}", target.display()));
            tracing::warn!(
                from = %target.display(),
                to = %backup.display(),
                "backing up unmanaged file"
            );
            fs::rename(&target, &backup).with_context(|| {
                format!("failed to back up {} to {}", target.display(), backup.display())
            })?;
            backed_up.push(backup);
        }
    }

    Ok(backed_up)
}

pub fn stow_dotfiles(repo_root: &Path) -> Result<()> {
    let home = home_dir()?;
    let repo_home = repo_root.join("home");

    tracing::info!(
        source = %repo_home.display(),
        target = %home.display(),
        "stowing dotfiles"
    );

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string();
    backup_conflicts(&repo_home, &home, &stamp)?;

    // Ensure ~/.config/ghostty exists so Ghostty's own directory stays local while
    // `config` is symlinked individually.
    fs::create_dir_all(home.join(".config/ghostty"))?;

    let home_str = home.to_string_lossy();
    let repo_str = repo_root.to_string_lossy();
    runner::run("stow", &["-R", "-t", &home_str, "-d", &repo_str, "home"])?;

    tracing::info!("dotfiles stowed");
    Ok(())
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("failed to read {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect_files(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!("dot-test-{label}-{}-{id}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn managed_check_handles_direct_and_folded_symlinks() {
        let root = unique_temp_dir("managed");
        let repo_home = root.join("repo/home");
        let fake_home = root.join("home");

        fs::create_dir_all(repo_home.join(".config/nvim")).unwrap();
        fs::create_dir_all(fake_home.join(".config")).unwrap();
        fs::write(repo_home.join(".zshrc"), "# zshrc").unwrap();
        fs::write(repo_home.join(".config/nvim/init.lua"), "-- init").unwrap();
        fs::write(fake_home.join(".unmanaged"), "local").unwrap();

        // Direct file symlink
        symlink(repo_home.join(".zshrc"), fake_home.join(".zshrc")).unwrap();
        // Tree-folded directory symlink (like GNU stow creates)
        symlink(repo_home.join(".config/nvim"), fake_home.join(".config/nvim")).unwrap();

        assert!(is_managed_by_repo(&fake_home.join(".zshrc"), &repo_home));
        assert!(is_managed_by_repo(
            &fake_home.join(".config/nvim/init.lua"),
            &repo_home
        ));
        assert!(!is_managed_by_repo(&fake_home.join(".unmanaged"), &repo_home));
        assert!(!is_managed_by_repo(&fake_home.join(".missing"), &repo_home));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn backup_conflicts_skips_tree_folded_files_and_backs_up_unmanaged() {
        let root = unique_temp_dir("backup");
        let repo_home = root.join("repo/home");
        let fake_home = root.join("home");

        fs::create_dir_all(repo_home.join(".config/nvim")).unwrap();
        fs::create_dir_all(fake_home.join(".config")).unwrap();
        fs::write(repo_home.join(".zshrc"), "# managed").unwrap();
        fs::write(repo_home.join(".config/nvim/init.lua"), "-- managed").unwrap();

        // Unmanaged local .zshrc that conflicts
        fs::write(fake_home.join(".zshrc"), "# old local").unwrap();
        // Tree-folded symlink that must NOT be renamed inside the repo
        symlink(repo_home.join(".config/nvim"), fake_home.join(".config/nvim")).unwrap();

        let backed_up = backup_conflicts(&repo_home, &fake_home, "12345").unwrap();

        assert_eq!(backed_up, vec![fake_home.join(".zshrc.bak.12345")]);
        assert!(!fake_home.join(".zshrc").exists());
        assert!(repo_home.join(".config/nvim/init.lua").exists());
        assert!(!repo_home.join(".config/nvim/init.lua.bak.12345").exists());

        fs::remove_dir_all(&root).unwrap();
    }
}
