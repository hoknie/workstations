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

impl WorkspaceOptions {
    // Override inherited help by argument ID while retaining the global parsers
    // so flags before and after "portal" reach the same dispatch checks.
    pub(in crate::cli) fn portal_args() -> Vec<clap::Arg> {
        use clap::Args;
        Self::augment_args(clap::Command::new("portal"))
            .get_arguments()
            .cloned()
            .map(|arg| {
                if arg.get_id() == "config" {
                    arg.help("Portal YAML file (optional for startup)")
                } else {
                    arg.hide(true)
                }
            })
            .collect()
    }
}
