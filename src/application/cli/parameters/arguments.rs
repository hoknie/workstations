use clap::{
    Parser,
    builder::styling::{AnsiColor, Styles},
};

use super::super::command::Command;

const STYLE: Styles = Styles::styled()
    .header(AnsiColor::Cyan.on_default().bold())
    .usage(AnsiColor::Cyan.on_default().bold())
    .literal(AnsiColor::Green.on_default().bold())
    .placeholder(AnsiColor::Yellow.on_default());

#[derive(Parser)]
#[command(name="ws",bin_name="ws",version,styles=STYLE,about="Workstation  -  Services and infrastructure")]
pub(in crate::cli) struct Cli {
    #[command(flatten)]
    pub(in crate::cli) workspace: super::super::workspace_options::WorkspaceOptions,
    /// Print JSON for commands that support it
    #[arg(long, global = true)]
    pub(in crate::cli) json: bool,
    #[command(subcommand)]
    pub(in crate::cli) command: Option<Command>,
}
impl Cli {
    pub(in crate::cli) fn parse_or_help() -> Option<Self> {
        match Cli::try_parse() {
            Ok(cli) => Some(cli),
            Err(error)
                if error.kind()
                    == clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand =>
            {
                if super::super::output::color_enabled() {
                    print!("{}", error.render().ansi());
                } else {
                    print!("{error}");
                }
                None
            }
            Err(error) => error.exit(),
        }
    }
}
