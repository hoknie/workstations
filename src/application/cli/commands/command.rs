use super::super::{
    binding_command::BindingCommand, profile_command::ProfileCommand, server_command::ServerCommand,
};
use clap::Subcommand;

use super::super::{
    auto_complete::Ide, config_command::ConfigCommand, dashboard::Dashboard,
    status_format::StatusFormat,
};

#[derive(Subcommand)]
pub(in crate::cli) enum Command {
    /// Manage personal workspaces and organization portals
    #[command(args(super::super::workspace_options::WorkspaceOptions::portal_args()))]
    Portal(crate::portal::Options),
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
    /// Validate, synchronize or render workspace configuration
    #[command(subcommand, arg_required_else_help = true)]
    Config(ConfigCommand),
    /// Inspect resources, health and ports
    #[command(visible_alias = "ps")]
    Status {
        /// Output format (default: std)
        #[arg(long, value_enum, conflicts_with = "json")]
        format: Option<StatusFormat>,
    },
    /// Manage the local dashboard
    #[command(arg_required_else_help = true)]
    Ui {
        /// Override ui.port (default 7310, 0 selects a free port)
        #[arg(long, global = true)]
        port: Option<u16>,
        /// Keep the server attached to the current terminal
        #[arg(long, global = true)]
        foreground: bool,
        /// Allow any local user to control the dashboard without pairing
        #[arg(long, global = true)]
        no_key: bool,
        #[command(subcommand)]
        action: Dashboard,
    },
    /// Start resources in dependency order
    Up {
        /// Start only the named resources, skipping dependencies outside the selection
        #[arg(long, requires = "resources")]
        no_deps: bool,
        resources: Vec<String>,
    },
    /// Stop selected resources
    Stop { resources: Vec<String> },
    /// Stop and start selected resources
    Restart {
        /// Restart only the named resources, skipping dependencies outside the selection
        #[arg(long, requires = "resources")]
        no_deps: bool,
        resources: Vec<String>,
    },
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
    /// Inspect, select or switch profiles
    #[command(subcommand, arg_required_else_help = true)]
    Profile(ProfileCommand),
    /// Inspect and override resource placement
    #[command(subcommand, arg_required_else_help = true)]
    Binding(BindingCommand),
    /// Manage remote access and tokens
    #[command(subcommand, arg_required_else_help = true)]
    Server(ServerCommand),
}
