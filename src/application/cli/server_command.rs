use super::{admin_args::AdminArgs, token_command::TokenCommand};

#[derive(clap::Subcommand)]
pub(super) enum ServerCommand {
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
            Status => "status",
            Enable => "enable",
            Disable => "disable",
            Reset => "reset",
            Token(TokenCommand::List) => "list",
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
                "generate"
            }
            Token(TokenCommand::Update {
                name,
                grants,
                status_only,
            }) => {
                args.name = Some(name);
                args.grants = grants;
                args.status_only = status_only;
                "update"
            }
            Token(TokenCommand::Revoke { name }) => {
                args.name = name;
                "revoke"
            }
        }
        .into();
        args
    }
}
