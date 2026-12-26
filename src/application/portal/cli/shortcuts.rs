use super::{access::Access, catalog::Catalog, maintenance::Maintenance, process::PortalProcess};
use crate::cli::browser::Browser;

// Reuse the same argument parsers for scripts written before command groups.
#[derive(clap::Subcommand)]
#[command(mut_subcommands = |cmd| cmd.hide(true))]
pub(crate) enum Shortcuts {
    #[command(flatten)]
    Process(PortalProcess),
    #[command(flatten)]
    Browser(Browser),
    Init,
    #[command(flatten)]
    Catalog(Catalog),
    #[command(flatten)]
    Access(Access),
    #[command(flatten)]
    Maintenance(Maintenance),
}
