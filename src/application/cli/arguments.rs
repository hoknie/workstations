use clap::{
    Parser,
    builder::styling::{AnsiColor, Styles},
};

use super::command::Command;

const STYLE: Styles = Styles::styled()
    .header(AnsiColor::Cyan.on_default().bold())
    .usage(AnsiColor::Cyan.on_default().bold())
    .literal(AnsiColor::Green.on_default().bold())
    .placeholder(AnsiColor::Yellow.on_default());

#[derive(Parser)]
#[command(name="ws",bin_name="ws",version,styles=STYLE,about="Workstation  -  Services and infrastructure",after_help="Examples\n  ws init\n  ws config check\n  ws --example ui\n  ws status\n  ws up api\n  ws logs i:db")]
pub(super) struct Cli {
    #[command(flatten)]
    pub(super) workspace: super::workspace_options::WorkspaceOptions,
    /// Print JSON for status, profile, binding, server or ui status
    #[arg(long, global = true)]
    pub(super) json: bool,
    #[command(subcommand)]
    pub(super) command: Option<Command>,
}
