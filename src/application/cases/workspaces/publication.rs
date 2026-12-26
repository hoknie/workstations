use super::session::Session;
use anyhow::{Result, ensure};
use infrastructure::environment::expand;
use serde_json::{Value, json};
use workspaces::ControlMethod;
use workspaces::{Diagnostic, text};

impl Session<'_> {
    pub(super) fn publication(&self) -> Result<Value> {
        let ws = self.env.ws;
        let doc = self.env.doc;
        ensure!(!self.station.preview, Diagnostic::preview_publication());
        let scope = &doc["scopes"]["registry"][&ws.scope];
        let instance = expand(text(&scope["instance"]), &self.env.global()?)?;
        let services = ws
            .resources
            .values()
            .filter(|r| !r.placement.remote)
            .map(|r| {
                let row = self.row(r, true);
                let allowed = if r.placement.method == ControlMethod::Command {
                    json!([])
                } else {
                    row["allowed"].clone()
                };
                json!({
                    "allowed": allowed,
                    "name": row["name"],
                    "kind": row["kind"],
                    "state": row["state"],
                    "health": row["health"],
                    "endpoints": row["endpoints"]
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({"instance": instance, "services": services}))
    }
}
