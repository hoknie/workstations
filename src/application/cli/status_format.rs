#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum StatusFormat {
    Std,
    Json,
    Yaml,
}
