#[derive(clap::Subcommand)]
pub(in crate::cli) enum BindingCommand {
    /// List manual overrides in the selected profile
    List,
    /// Show effective scope, control and manual overrides
    Show { resource: String },
    /// Replace manual overrides for a resource
    Set {
        resource: String,
        #[arg(long, required_unless_present = "control")]
        scope: Option<String>,
        #[arg(long, required_unless_present = "scope")]
        control: Option<String>,
    },
    /// Clear both overrides for a resource
    Reset { resource: String },
}
