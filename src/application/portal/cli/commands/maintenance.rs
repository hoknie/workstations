use std::path::PathBuf;

#[derive(clap::Subcommand)]
pub(crate) enum Maintenance {
    /// Review audit records
    Audit {
        #[arg(long, default_value = "json", value_enum)]
        format: super::super::AuditFormat,
    },
    /// Export an encrypted database snapshot
    Backup,
    /// Restore an encrypted snapshot while stopped
    Restore {
        file: PathBuf,
        #[arg(long)]
        confirm: bool,
    },
}
