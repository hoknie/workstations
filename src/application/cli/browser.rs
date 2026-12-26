#[derive(clap::Subcommand, Clone, Copy)]
pub(crate) enum Browser {
    /// Print a single-use pairing code valid for two minutes
    Pair,
}
