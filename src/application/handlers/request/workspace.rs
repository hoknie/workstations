use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input<A = workspaces::Operation> {
    pub action: A,
    #[serde(default)]
    pub force: bool,
    #[serde(default)]
    pub no_deps: bool,
    #[serde(default)]
    pub names: Vec<String>,
    pub profile: Option<String>,
    pub next_profile: Option<String>,
    pub binding: Option<workspaces::transfers::selection::Binding>,
    #[serde(default)]
    pub log_offset: u16,
    pub task: Option<String>,
    pub ttl_seconds: Option<u64>,
    pub token_name: Option<String>,
    pub grants: Option<infrastructure::storage::server::Grants>,
}

// Keep unknown commands distinct from malformed JSON on both transports.
impl Input<String> {
    pub(crate) fn parse(self) -> Result<Input, workspaces::Diagnostic> {
        Ok(Input {
            action: self
                .action
                .parse()
                .map_err(|_| workspaces::Diagnostic::unsupported_operation())?,
            force: self.force,
            no_deps: self.no_deps,
            names: self.names,
            profile: self.profile,
            next_profile: self.next_profile,
            binding: self.binding,
            log_offset: self.log_offset,
            task: self.task,
            ttl_seconds: self.ttl_seconds,
            token_name: self.token_name,
            grants: self.grants,
        })
    }
}
