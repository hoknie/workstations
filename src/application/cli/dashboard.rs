use crate::cli::{browser::Browser, process::Process};
use clap::Subcommand;

#[derive(Subcommand, Clone, Copy)]
pub(super) enum Dashboard {
    /// Start, inspect, restart or stop the server
    #[command(subcommand, arg_required_else_help = true)]
    Process(Process),
    /// Connect another browser
    #[command(subcommand, arg_required_else_help = true)]
    Browser(Browser),
    #[command(hide = true)]
    Start,
    #[command(hide = true)]
    Pair,
    #[command(hide = true)]
    Status,
    #[command(hide = true)]
    Restart,
    /// Cancel the current dashboard operation immediately
    Cancel,
    #[command(hide = true)]
    Stop,
}

impl Dashboard {
    // Keep the original short forms working in scripts.
    pub(super) fn into_action(self) -> Self {
        match self {
            Self::Browser(Browser::Pair) => Self::Pair,
            Self::Process(command) => match command {
                Process::Start => Self::Start,
                Process::Status => Self::Status,
                Process::Restart => Self::Restart,
                Process::Stop => Self::Stop,
            },
            other => other,
        }
    }
}
