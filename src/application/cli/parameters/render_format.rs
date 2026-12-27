#[derive(Clone, Copy, clap::ValueEnum)]
pub(in crate::cli) enum RenderFormat {
    Json,
    Yaml,
}

impl RenderFormat {
    pub(in crate::cli) fn print(self, document: &serde_json::Value) -> anyhow::Result<()> {
        match self {
            Self::Json => println!("{}", serde_json::to_string_pretty(document)?),
            Self::Yaml => print!("{}", yaml_serde::to_string(document)?),
        }
        Ok(())
    }
}
