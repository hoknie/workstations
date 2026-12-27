use super::super::variable::parse_var;
use std::path::PathBuf;

#[derive(clap::Args)]
pub(in crate::cli) struct WorkspaceOptions {
    /// Workspace YAML file (default: ./workspace.yaml, then ~/.config/workstation/workspace.yaml)
    #[arg(short, long, global = true, conflicts_with = "example")]
    pub(in crate::cli) config: Option<PathBuf>,
    /// Explore the sample without running commands or probes
    #[arg(long, global = true)]
    pub(in crate::cli) example: bool,
    /// Override the saved profile or YAML default_profile
    #[arg(short, long, global = true)]
    pub(in crate::cli) profile: Option<String>,
    /// Restrict controls by runtime mode
    #[arg(long,global=true,default_value_t=workspaces::RunMode::Development)]
    pub(in crate::cli) mode: workspaces::RunMode,
    /// Override a variable (repeatable)
    #[arg(long="set",global=true,value_name="KEY=VALUE",value_parser=parse_var)]
    pub(in crate::cli) vars: Vec<(String, String)>,
}
