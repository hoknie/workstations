use super::variable::parse_var;
use std::path::PathBuf;

#[derive(clap::Args)]
pub(super) struct WorkspaceOptions {
    /// Workspace YAML file (default: ./workspace.yaml, then ~/.config/workstation/workspace.yaml)
    #[arg(short, long, global = true, conflicts_with = "example")]
    pub(super) config: Option<PathBuf>,
    /// Explore the sample without running commands or probes
    #[arg(long, global = true)]
    pub(super) example: bool,
    /// Override the saved profile or YAML default_profile
    #[arg(short, long, global = true)]
    pub(super) profile: Option<String>,
    /// Restrict controls by runtime mode
    #[arg(long,global=true,default_value="development",value_parser=["development","production"])]
    pub(super) mode: String,
    /// Override a variable (repeatable)
    #[arg(long="set",global=true,value_name="KEY=VALUE",value_parser=parse_var)]
    pub(super) vars: Vec<(String, String)>,
}
