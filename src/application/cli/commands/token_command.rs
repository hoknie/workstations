#[derive(clap::Subcommand)]
pub(in crate::cli) enum TokenCommand {
    /// Show token availability and grants without exposing keys
    List,
    /// Issue a new key, invalidating the previous one. Omit NAME for the legacy status-only key
    Generate {
        name: Option<String>,
        /// Repeat for each resource, e.g. --grant i:db=logs,restart
        #[arg(long = "grant", requires = "name", value_name = "ID=ACTION,...")]
        grants: Vec<String>,
        /// Expire after 1 to 31536000 seconds (default: never)
        #[arg(long)]
        ttl_seconds: Option<u64>,
        /// Issue a named key without resource grants
        #[arg(long, requires = "name", conflicts_with = "grants")]
        status_only: bool,
    },
    /// Revoke a named key or the legacy key if NAME is omitted
    Revoke { name: Option<String> },
}
