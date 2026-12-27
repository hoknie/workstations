#[derive(clap::Subcommand, Clone, Copy)]
pub(crate) enum Process {
    /// Start in the background or print the running server URL
    Start,
    /// Show the running state without exposing the session key
    Status,
    /// Reload settings and restart only the server
    Restart,
    /// Stop the server without stopping workspace services
    Stop,
}
