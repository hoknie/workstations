use super::super::{admin_args::AdminArgs, token_command::TokenCommand};
use crate::cases::servers::ServerAction;

#[derive(clap::Subcommand)]
pub(in crate::cli) enum ServerCommand {
    /// Inspect server mode and access
    Status,
    /// Enable publication
    Enable,
    /// Disable publication without revoking keys
    Disable,
    /// Restore the configured server mode
    Reset,
    /// Manage access tokens
    #[command(subcommand, arg_required_else_help = true)]
    Token(TokenCommand),
}

impl From<ServerCommand> for AdminArgs {
    fn from(command: ServerCommand) -> Self {
        use ServerCommand::*;
        let mut args = Self::default();
        args.task = match command {
            Status => ServerAction::Status,
            Enable => ServerAction::Enable,
            Disable => ServerAction::Disable,
            Reset => ServerAction::Reset,
            Token(TokenCommand::List) => {
                args.list = true;
                ServerAction::Status
            }
            Token(TokenCommand::Generate {
                name,
                grants,
                ttl_seconds,
                status_only,
            }) => {
                args.name = name;
                args.grants = grants;
                args.ttl_seconds = ttl_seconds;
                args.status_only = status_only;
                ServerAction::Generate
            }
            Token(TokenCommand::Revoke { name }) => {
                args.name = name;
                ServerAction::Revoke
            }
        };
        args
    }
}
