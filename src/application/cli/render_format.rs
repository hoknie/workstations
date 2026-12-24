#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum RenderFormat {
    Json,
    Yaml,
}

impl RenderFormat {
    pub(super) fn print(self, document: &serde_json::Value) -> anyhow::Result<()> {
        match self {
            Self::Json => println!("{}", serde_json::to_string_pretty(document)?),
            Self::Yaml => print!("{}", yaml_serde::to_string(document)?),
        }
        Ok(())
    }
}
