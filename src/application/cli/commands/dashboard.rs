use crate::cli::{browser::Browser, daemon::Daemon, process::Process};
use clap::Subcommand;

#[derive(Subcommand, Clone, Copy)]
pub(in crate::cli) enum Dashboard {
    #[command(flatten)]
    Direct(Process),
    /// Manage the server using its current supervision setting
    #[command(subcommand, arg_required_else_help = true)]
    Process(Process),
    /// Manage automatic recovery with launchd or systemd --user
    #[command(subcommand, arg_required_else_help = true)]
    Daemon(Daemon),
    /// Connect another browser
    #[command(subcommand, arg_required_else_help = true)]
    Browser(Browser),
    #[command(hide = true)]
    Pair,
    /// Cancel the current dashboard operation immediately
    Cancel,
}

impl Dashboard {
    pub(in crate::cli) fn into_action(self) -> Self {
        match self {
            Self::Browser(Browser::Pair) => Self::Pair,
            Self::Direct(action) | Self::Daemon(Daemon::Process(action)) => Self::Process(action),
            other => other,
        }
    }
}
