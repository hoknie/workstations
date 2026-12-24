use clap::Subcommand;

use super::{auto_complete::Ide, dashboard::Dashboard, status_format::StatusFormat};

#[derive(Subcommand)]
pub(super) enum Command {
    /// Manage server mode and tokens. Generate rotates a key, update replaces its grants.
    Admin {
        #[arg(default_value = "status", value_parser = ["status", "enable", "disable", "generate", "revoke", "reset","update"])]
        task: String,
        /// Named token. Omit for the legacy status-only key.
        #[arg(long)]
        name: Option<String>,
        /// Repeat for each resource, e.g. --grant i:db=logs,restart
        #[arg(long = "grant", requires = "name", value_name = "ID=ACTION,...")]
        grants: Vec<String>,
        /// Expire a generated token after 1 to 31536000 seconds (default: never)
        #[arg(long)]
        ttl_seconds: Option<u64>,
        /// Explicitly remove all resource grants from a named token
        #[arg(long, requires = "name", conflicts_with = "grants")]
        status_only: bool,
    },
    /// Inspect resources, health and ports
    #[command(visible_alias = "ps")]
    Status {
        /// Output format (default: std)
        #[arg(long, value_enum, conflicts_with = "json")]
        format: Option<StatusFormat>,
    },
    /// Validate YAML, references and dependencies and check the editor schema version
    Check,
    /// Synchronize editor schemas and included YAML files.
    Sync,
    /// Start the local dashboard in the background or print its URL
    Ui {
        /// Keep the server attached to the current terminal
        #[arg(long, global = true)]
        foreground: bool,
        /// Allow any local user to open the dashboard without a private link
        #[arg(long, global = true)]
        no_key: bool,
        #[command(subcommand)]
        action: Option<Dashboard>,
    },
    /// Start resources in dependency order
    Up { resources: Vec<String> },
    /// Stop selected resources
    Stop { resources: Vec<String> },
    /// Stop and start selected resources
    Restart { resources: Vec<String> },
    /// Stop the managed stack
    Down,
    /// Show recent logs from one resource or all readable resources
    Logs {
        resource: Option<String>,
        /// Show N lines per resource and follow new output (default without --tail: 50 lines and exit)
        #[arg(long, value_name = "N")]
        tail: Option<usize>,
        /// Continue streaming new lines until Ctrl+C
        #[arg(short, long)]
        follow: bool,
        /// Exit after printing the requested lines, even with --tail
        #[arg(long, conflicts_with = "follow")]
        no_follow: bool,
    },
    /// Run a named YAML action
    Action { resource: String, task: String },
    /// Select and remember a profile (omit the ID to restore the YAML default)
    Profile { id: Option<String> },
    /// Override scope or control for this profile (omit both to reset)
    Bind {
        resource: String,
        #[arg(long)]
        scope: Option<String>,
        #[arg(long)]
        control: Option<String>,
    },
    /// Create workspace.yaml if missing and initialize configured environment values
    Init {
        /// Target ~/.config/workstation/workspace.yaml instead of ./workspace.yaml
        #[arg(long)]
        global: bool,
        /// Add or update the editor schema link for this version without initializing .env
        #[arg(long)]
        schema: bool,
        /// Install local schema and IDE support for !include without initializing .env
        #[arg(long, value_enum, value_name = "IDE", conflicts_with = "example")]
        auto_complete: Option<Ide>,
    },
}
