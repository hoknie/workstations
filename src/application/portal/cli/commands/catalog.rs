use super::super::manage::Manage;
use std::path::PathBuf;

#[derive(clap::Subcommand)]
pub(crate) enum Catalog {
    /// Register or connect an outbound workspace agent
    Join {
        url: String,
        #[arg(long)]
        workspace: PathBuf,
        #[arg(long)]
        token: Option<String>,
    },
    /// Register, update or forget a workspace
    #[command(arg_required_else_help = true)]
    Workspace(Manage),
    /// Register an organization origin
    #[command(arg_required_else_help = true)]
    Organization(Manage),
    /// Exchange a one-time pairing code, or print the login URL
    Login {
        id: String,
        #[arg(long)]
        code: Option<String>,
    },
    /// Revoke a paired session
    Logout { id: String },
}
