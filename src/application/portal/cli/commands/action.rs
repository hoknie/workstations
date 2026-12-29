use super::super::{
    ConfigAction, access::Access, catalog::Catalog, maintenance::Maintenance,
    process::PortalProcess, shortcuts::Shortcuts,
};
use crate::lifecycle::{browser::Browser, daemon::Daemon, process::Process};

#[derive(clap::Subcommand)]
pub(crate) enum Action {
    // Register the hidden flat syntax before adding the public command groups.
    #[command(flatten)]
    Shortcuts(Shortcuts),
    #[command(flatten)]
    Direct(Process),
    /// Manage automatic recovery with launchd or systemd --user
    #[command(subcommand, arg_required_else_help = true)]
    Daemon(Daemon),
    /// Start, inspect, restart or stop Portal
    #[command(subcommand, arg_required_else_help = true)]
    Process(PortalProcess),
    /// Serve MCP over stdio for one registered local workspace
    Mcp { workspace: String },
    /// Connect another browser
    #[command(subcommand, arg_required_else_help = true)]
    Browser(Browser),
    /// Create, validate or render Portal settings
    #[command(subcommand, arg_required_else_help = true, alias = "configuration")]
    Config(ConfigAction),
    /// Manage workspaces, organizations and agent connections
    #[command(subcommand, arg_required_else_help = true, alias = "workspaces")]
    Catalog(Catalog),
    /// Manage team members, permissions and credentials
    #[command(subcommand, arg_required_else_help = true, alias = "team-access")]
    Access(Access),
    /// Review audit events, back up or restore Portal
    #[command(subcommand, arg_required_else_help = true)]
    Maintenance(Maintenance),
}

impl Action {
    pub(in crate::portal::cli) fn into_action(self) -> Self {
        match self {
            Self::Direct(action) | Self::Daemon(Daemon::Process(action)) => {
                Self::Process(PortalProcess::Common(action))
            }
            Self::Shortcuts(old) => match old {
                Shortcuts::Serve => Self::Process(PortalProcess::Serve),
                Shortcuts::Browser(action) => Self::Browser(action),
                Shortcuts::Init => Self::Config(ConfigAction::Init),
                Shortcuts::Catalog(action) => Self::Catalog(action),
                Shortcuts::Access(action) => Self::Access(action),
                Shortcuts::Maintenance(action) => Self::Maintenance(action),
            },
            other => other,
        }
    }
}
