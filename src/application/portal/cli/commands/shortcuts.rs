use super::super::{access::Access, catalog::Catalog, maintenance::Maintenance};
use crate::lifecycle::browser::Browser;

// Reuse the same argument parsers for scripts written before command groups.
#[derive(clap::Subcommand)]
#[command(mut_subcommands = |cmd| cmd.hide(true))]
pub(crate) enum Shortcuts {
    Serve,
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
