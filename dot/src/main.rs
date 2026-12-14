mod cli;
mod distro;
mod doctor;
mod packages;
mod runner;
mod stow;

use anyhow::Result;
use clap::Parser;
use tracing_subscriber::EnvFilter;

use crate::cli::{Cli, Command};
use crate::distro::Distro;

fn main() {
    let cli = Cli::parse();
    init_tracing(cli.verbose);

    if let Err(err) = run(cli) {
        tracing::error!("{err:#}");
        std::process::exit(1);
    }
}

/// Initializes stderr logging, honoring `RUST_LOG` when set and falling back to
/// `debug` with module targets when `--verbose` is passed.
fn init_tracing(verbose: bool) {
    let default_level = if verbose { "debug" } else { "info" };
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .without_time()
        .with_target(verbose)
        .with_writer(std::io::stderr)
        .init();
}

fn run(cli: Cli) -> Result<()> {
    let repo_root = stow::resolve_repo_root(cli.repo.as_deref())?;

    match cli.command {
        Command::Install => {
            let distro = Distro::detect()?;
            tracing::info!(%distro, "detected distro");
            packages::install_packages(distro)?;
            stow::stow_dotfiles(&repo_root)?;
            packages::set_default_shell()?;
            packages::sync_nvim_plugins(&repo_root)?;
            tracing::info!("bootstrap complete; run 'dot doctor' to verify your environment");
        }
        Command::Stow => {
            stow::stow_dotfiles(&repo_root)?;
        }
        Command::Update(args) => {
            let plan = args.resolve();
            let distro = Distro::detect()?;

            if plan.dotfiles {
                packages::upgrade_dotfiles(&repo_root)?;
            }
            if plan.system {
                packages::upgrade_system(distro)?;
            }
            if plan.tools {
                packages::upgrade_tools(distro, &repo_root)?;
            }
            if plan.nvim {
                packages::sync_nvim_plugins(&repo_root)?;
            }
            tracing::info!("upgrade complete");
        }
        Command::Doctor => {
            doctor::run(&repo_root)?;
        }
    }

    Ok(())
}
