use anyhow::Result;
use infrastructure::providers::application_state::ApplicationState;
use serde_json::{Value, json};

use workspaces::storage::selection::SelectionStore;

/// Read effective placement without probing services or revealing control definitions.
pub fn bindings(station: &ApplicationState, resource: Option<&str>) -> Result<Value> {
    let ws =
        station
            .store
            .load()?
            .resolve_workspace(&station.config, &station.profile, station.mode)?;
    let selected = resource.map(|id| ws.get(id)).transpose()?;
    let rows = ws
        .resources
        .values()
        .filter(|r| selected.map_or_else(|| r.binding.is_some(), |item| item.name == r.name))
        .map(|r| {
            json!({
                "name": r.name, "scope":r.placement.scope,
                "control": r.placement.method.published(r.placement.remote),
                "binding": r.binding
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({"profile":station.profile,"resources":rows}))
}
