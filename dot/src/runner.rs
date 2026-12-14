use std::env;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use anyhow::{Context, Result, bail};

/// Searches `PATH` for an executable file named `bin`.
pub fn which(bin: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if let Ok(meta) = candidate.metadata()
            && meta.is_file()
            && (meta.permissions().mode() & 0o111 != 0)
        {
            return Some(candidate);
        }
    }
    None
}

/// Returns true when `bin` is found as an executable on `PATH`.
pub fn command_exists(bin: &str) -> bool {
    which(bin).is_some()
}

/// Executes `program` with inherited stdio so interactive tools like `sudo`, `chsh`,
/// and package managers can prompt the user directly.
pub fn run(program: &str, args: &[&str]) -> Result<()> {
    tracing::debug!(program, ?args, "executing command");
    let status = Command::new(program)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .with_context(|| format!("failed to execute '{program}'"))?;

    if !status.success() {
        bail!("command failed ({status}): {program} {}", args.join(" "));
    }
    Ok(())
}

/// Executes `program` inside `dir` with inherited stdio.
pub fn run_in(dir: &Path, program: &str, args: &[&str]) -> Result<()> {
    tracing::debug!(dir = %dir.display(), program, ?args, "executing command in directory");
    let status = Command::new(program)
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .with_context(|| format!("failed to execute '{program}' in {}", dir.display()))?;

    if !status.success() {
        bail!("command failed ({status}): {program} {}", args.join(" "));
    }
    Ok(())
}

/// Runs `program` and captures its stdout and stderr for inspection.
pub fn capture(program: &str, args: &[&str]) -> Result<Output> {
    tracing::debug!(program, ?args, "capturing command output");
    Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("failed to capture output from '{program}'"))
}
