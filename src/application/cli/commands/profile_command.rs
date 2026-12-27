#[derive(clap::Subcommand)]
pub(in crate::cli) enum ProfileCommand {
    /// List profiles and mark the current selection
    List,
    /// Print the effective profile
    Current,
    /// Remember a profile without restarting resources
    Use {
        #[arg(value_parser = clap::builder::NonEmptyStringValueParser::new())]
        name: String,
    },
    /// Stop the current stack, select a profile and start its stack
    Switch {
        #[arg(value_parser = clap::builder::NonEmptyStringValueParser::new())]
        name: String,
    },
    /// Restore the YAML default without restarting resources
    Reset,
}
