use super::super::render_format::RenderFormat;

#[derive(clap::Subcommand)]
pub(in crate::cli) enum ConfigCommand {
    /// Validate YAML, references, dependencies and the editor schema version
    Check,
    /// Synchronize editor schemas and included YAML files
    Sync {
        /// Watch included files and wildcard directories until stopped
        #[arg(long)]
        watch: bool,
    },
    /// Print the merged configuration, including any secrets written in YAML
    Render {
        #[arg(long, value_enum, default_value = "yaml")]
        format: RenderFormat,
    },
}
