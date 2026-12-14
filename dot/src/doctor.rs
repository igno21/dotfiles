use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::distro::Distro;
use crate::runner;
use crate::stow;

const MANAGED_PATHS: &[&str] = &[
    ".zshenv",
    ".zshrc",
    ".config/zsh/toolchains.zsh",
    ".config/ghostty/config",
    ".config/starship.toml",
    ".config/paru/paru.conf",
    ".config/nvim",
];

const REQUIRED_COMMANDS: &[&str] = &["zsh", "ghostty", "nvim", "starship", "fzf", "stow", "git", "rg"];

const ZSH_PROBE_SCRIPT: &str = r#"
echo "MAIN=$(bindkey -lL main)"
echo "RIGHT=$(bindkey -M viins "^[[C")"
echo "LEFT=$(bindkey -M viins "^[[D")"
echo "BS=$(bindkey -M viins "^?")"
echo "CTRL_R=$(bindkey -M viins "^R")"
echo "VICMD_V=$(bindkey -M vicmd "v")"
echo "AUTOSUGGEST=$(( $+widgets[autosuggest-accept] ))"
"#;

/// Runs all dotfiles health checks and prints a structured checklist to stdout.
pub fn run(repo_root: &Path) -> Result<()> {
    let distro = Distro::detect()?;
    let home = stow::home_dir()?;
    let repo_home = repo_root.join("home");
    let mut failures = 0usize;

    print_section(&format!(
        "Running dotfiles doctor (distro: {distro}, repo: {})",
        repo_root.display()
    ));

    print_section("Checking managed symlinks");
    for rel in MANAGED_PATHS {
        let target = home.join(rel);
        if stow::is_managed_by_repo(&target, &repo_home) {
            let resolved = fs::canonicalize(&target)?;
            print_ok(&format!(
                "managed: {} -> {}",
                target.display(),
                resolved.display()
            ));
        } else {
            print_err(&format!("symlink missing or unmanaged: {}", target.display()));
            failures += 1;
        }
    }

    if home.join(".config/ghostty/config.ghostty").exists() {
        print_warn("Extra ~/.config/ghostty/config.ghostty exists alongside config.");
    }

    print_section("Checking required tools");
    for cmd in REQUIRED_COMMANDS {
        if let Some(path) = runner::which(cmd) {
            print_ok(&format!("command: {cmd} ({})", path.display()));
        } else {
            print_err(&format!("command missing: {cmd}"));
            failures += 1;
        }
    }

    print_section("Checking zsh-autosuggestions");
    let autosuggest_paths = [
        Path::new("/usr/share/zsh-autosuggestions/zsh-autosuggestions.zsh").to_path_buf(),
        Path::new("/usr/share/zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh")
            .to_path_buf(),
        home.join(".zsh/zsh-autosuggestions/zsh-autosuggestions.zsh"),
    ];
    if let Some(found) = autosuggest_paths.iter().find(|p| p.is_file()) {
        print_ok(&format!("zsh-autosuggestions ({})", found.display()));
    } else {
        print_err("zsh-autosuggestions not found in standard paths");
        failures += 1;
    }

    print_section("Validating Ghostty config");
    match runner::capture("ghostty", &["+validate-config"]) {
        Ok(out) if out.status.success() => print_ok("ghostty +validate-config passed"),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            print_err(&format!("ghostty +validate-config failed: {}", stderr.trim()));
            failures += 1;
        }
        Err(e) => {
            print_err(&format!("could not run ghostty +validate-config: {e}"));
            failures += 1;
        }
    }

    print_section("Verifying fresh Zsh shell keymaps (no inherited EDITOR)");
    let user = std::env::var("USER").unwrap_or_default();
    tracing::debug!("spawning clean interactive zsh probe");
    let probe = Command::new("zsh")
        .env_clear()
        .env("HOME", &home)
        .env("USER", &user)
        .env("PATH", "/usr/local/bin:/usr/bin:/bin")
        .env("TERM", "xterm-ghostty")
        .args(["-ic", ZSH_PROBE_SCRIPT])
        .output()
        .context("failed to launch fresh zsh probe")?;

    let probe_stdout = String::from_utf8_lossy(&probe.stdout);
    for check in verify_zsh_probe(&probe_stdout) {
        match check {
            Ok(msg) => print_ok(&msg),
            Err(msg) => {
                print_err(&msg);
                failures += 1;
            }
        }
    }

    if failures > 0 {
        bail!("doctor found {failures} issue(s)");
    }
    print_ok("All checks passed!");
    Ok(())
}

/// Prints a section heading in the doctor checklist.
fn print_section(msg: &str) {
    println!("\x1b[1;34m==>\x1b[0m {msg}");
}

/// Prints a passing check row in the doctor checklist.
fn print_ok(msg: &str) {
    println!("\x1b[1;32m[ok]\x1b[0m {msg}");
}

/// Prints a non-fatal warning row in the doctor checklist.
fn print_warn(msg: &str) {
    println!("\x1b[1;33m[warn]\x1b[0m {msg}");
}

/// Prints a failing check row in the doctor checklist.
fn print_err(msg: &str) {
    eprintln!("\x1b[1;31m[err]\x1b[0m {msg}");
}

fn verify_zsh_probe(output: &str) -> Vec<std::result::Result<String, String>> {
    let checks: &[(&str, &str, &str)] = &[
        (
            "MAIN=",
            "MAIN=bindkey -A viins main",
            "fresh zsh starts directly in viins mode",
        ),
        (
            "RIGHT=",
            "RIGHT=\"^[[C\" forward-char",
            "viins Right Arrow -> forward-char (multiline cursor + autosuggestions)",
        ),
        (
            "LEFT=",
            "LEFT=\"^[[D\" backward-char",
            "viins Left Arrow -> backward-char (wraps across lines)",
        ),
        (
            "BS=",
            "BS=\"^?\" backward-delete-char",
            "viins Backspace -> backward-delete-char",
        ),
        (
            "CTRL_R=",
            "CTRL_R=\"^R\" fzf-history-widget",
            "viins Ctrl+R -> fzf-history-widget",
        ),
        (
            "VICMD_V=",
            "VICMD_V=\"v\" edit-command-line",
            "vicmd v -> edit-command-line",
        ),
        (
            "AUTOSUGGEST=",
            "AUTOSUGGEST=1",
            "zsh-autosuggestions widget loaded",
        ),
    ];

    checks
        .iter()
        .map(|(prefix, expected, label)| {
            let actual = output
                .lines()
                .find(|line| line.starts_with(prefix))
                .unwrap_or("<missing>");
            if actual == *expected {
                Ok((*label).to_string())
            } else {
                Err(format!("{label}: expected '{expected}', got '{actual}'"))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zsh_probe_passes_on_expected_output() {
        let sample = "\
MAIN=bindkey -A viins main
RIGHT=\"^[[C\" forward-char
LEFT=\"^[[D\" backward-char
BS=\"^?\" backward-delete-char
CTRL_R=\"^R\" fzf-history-widget
VICMD_V=\"v\" edit-command-line
AUTOSUGGEST=1
";
        let results = verify_zsh_probe(sample);
        assert!(results.iter().all(|r| r.is_ok()));
    }

    #[test]
    fn zsh_probe_flags_emacs_and_broken_right_arrow() {
        let sample = "\
MAIN=bindkey -A emacs main
RIGHT=\"^[[C\" autosuggest-accept
LEFT=\"^[[D\" backward-char
BS=\"^?\" backward-delete-char
CTRL_R=\"^R\" fzf-history-widget
VICMD_V=\"v\" edit-command-line
AUTOSUGGEST=1
";
        let results = verify_zsh_probe(sample);
        let failures: Vec<_> = results.into_iter().filter_map(Result::err).collect();
        assert_eq!(failures.len(), 2);
        assert!(failures[0].contains("viins mode"));
        assert!(failures[1].contains("Right Arrow"));
    }
}
