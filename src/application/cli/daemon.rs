use super::process::Process;

#[derive(clap::Subcommand, Clone, Copy)]
pub(crate) enum Daemon {
    /// Enable automatic recovery for future starts without starting the server
    Enable,
    /// Remove the supervision setting after stopping the daemon
    Disable,
    #[command(flatten)]
    Process(Process),
}
