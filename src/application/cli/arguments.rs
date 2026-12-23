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
#[command(name="ws",version,styles=STYLE,about="Workstation  -  Services and infrastructure",after_help="Examples\n  ws init\n  ws init --global\n  ws --example ui\n  ws check -c config/config.yaml\n  ws up api\n  ws logs i:db")]
pub(super) struct Cli {
    #[command(flatten)]
    pub(super) workspace: super::workspace_options::WorkspaceOptions,
    /// Print a JSON snapshot
    #[arg(long, global = true)]
    pub(super) json: bool,
    /// Override ui.port (default 7310, 0 selects a free port)
    #[arg(long, global = true)]
    pub(super) port: Option<u16>,
    #[command(subcommand)]
    pub(super) command: Option<Command>,
}
