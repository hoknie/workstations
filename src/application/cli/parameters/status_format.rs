#[derive(Clone, Copy, clap::ValueEnum)]
pub(in crate::cli) enum StatusFormat {
    Std,
    Json,
    Yaml,
}
