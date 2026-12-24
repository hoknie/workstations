use clap::Subcommand;

#[derive(Subcommand)]
pub(super) enum Dashboard {
    /// Start the dashboard or recover its URL
    Start,
    /// Check whether the dashboard is running without printing its key
    Status,
    /// Reload the dashboard and print its URL, leaving services running
    Restart,
    /// Cancel the current dashboard operation immediately
    Cancel,
    /// Stop only the dashboard for this workspace
    Stop,
}
