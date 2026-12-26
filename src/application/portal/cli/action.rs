use super::{manage::Manage, object::Object};
use std::path::PathBuf;
#[derive(clap::Subcommand)]
pub(crate) enum Action {
    /// Create a starter portal.yaml without overwriting existing settings
    Init,
    /// Check, render or synchronize the Portal schema
    Config {
        #[arg(value_parser=["check","render","sync"])]
        action: String,
    },
    /// Start the personal portal
    Start,
    /// Print the running state without exposing session tokens
    Status,
    /// Stop the Portal process without stopping workspace services
    Stop,
    /// Restart only the Portal process
    Restart,
    /// Serve the organization Portal in the foreground
    Serve,
    /// Register or connect an outbound workspace agent
    Join {
        url: String,
        #[arg(long)]
        workspace: PathBuf,
        #[arg(long)]
        token: Option<String>,
    },
    /// Register, update or forget a workspace
    Workspace(Manage),
    /// Register an organization origin
    Organization(Manage),
    /// Exchange a one-time pairing code, or print the login URL
    Login {
        id: String,
        #[arg(long)]
        code: Option<String>,
    },
    /// Revoke a paired session
    Logout { id: String },
    /// Issue an owner recovery link on the server
    Recover,
    /// Manage users
    User(Object),
    /// Manage roles
    Role(Object),
    /// Manage groups
    Group(Object),
    /// Manage service credentials
    Token(Object),
    /// Manage invitations
    Invitation(Object),
    /// Review audit records
    Audit {
        #[arg(long,default_value="json",value_parser=["json","csv"])]
        format: String,
    },
    /// Export an encrypted database snapshot
    Backup,
    /// Restore an encrypted snapshot while stopped
    Restore {
        file: PathBuf,
        #[arg(long)]
        confirm: bool,
    },
}
