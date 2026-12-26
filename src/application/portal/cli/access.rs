use super::object::Object;

#[derive(clap::Subcommand)]
pub(crate) enum Access {
    /// Issue an owner recovery link on the server
    Recover,
    /// Manage users
    #[command(arg_required_else_help = true)]
    User(Object),
    /// Manage roles
    #[command(arg_required_else_help = true)]
    Role(Object),
    /// Manage groups
    #[command(arg_required_else_help = true)]
    Group(Object),
    /// Manage service credentials
    #[command(arg_required_else_help = true)]
    Token(Object),
    /// Manage invitations
    #[command(arg_required_else_help = true)]
    Invitation(Object),
}
