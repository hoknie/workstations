use super::super::{directory::describe, target::names};
use crate::cases::workspaces::WorkspaceCommand;
use crate::cases::workspaces::{Access, execute_locked, switch_locked};
use anyhow::{Context, Result, ensure};
use infrastructure::providers::application_state::ApplicationState;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};
use workspaces::Operation as Op;

use workspaces::{items, strings, text};

pub(in crate::portal::engine) fn load(entry: &Value) -> Result<ApplicationState> {
    let path = Path::new(entry["path"].as_str().context("workspace missing")?);
    ensure!(path == path.canonicalize()?, "workspace must be relinked");
    ApplicationState::load(
        path,
        None,
        entry["mode"]
            .as_str()
            .map(str::parse)
            .transpose()
            .context("unknown workspace mode")?
            .unwrap_or(workspaces::RunMode::Development),
    )
}

pub(in crate::portal::engine) fn read(path: &Value, action: Op) -> Result<Value> {
    let mut station = load(path)?;
    if action == Op::Describe {
        return describe(&station);
    }
    ensure!(action == Op::Status, "unknown read");
    let profile = station.profile.clone();
    execute_locked(
        &mut station,
        WorkspaceCommand {
            profile: &profile,
            operation: Op::Observe,
            names: &[],
            task: None,
            log_offset: 0,
        },
        Access::Portal(None, &BTreeSet::new()),
    )
}

pub(in crate::portal::engine) fn perform(entry: &Value, request: &Value) -> Result<Value> {
    let mut station = load(entry)?;
    let action = text(&request["action"])
        .parse::<Op>()
        .map_err(|_| anyhow::anyhow!("unsupported workspace operation"))?;
    let write = !matches!(
        action,
        Op::Logs | Op::Runtime | Op::Variables | Op::Placement
    );
    let _guard = if write { station.lock()? } else { None };
    if write {
        ensure!(!station.preview, "preview is read-only");
        // Reload the stored selection after acquiring the CLI's mutation lock.
        station = load(entry)?;
    }
    let info = describe(&station)?;
    let profile = station.profile.clone();
    ensure!(
        request["revision"] == info["revision"] && request["profile"] == profile,
        "workspace changed"
    );
    let targets = names(request)?;
    let startable: BTreeSet<_> = strings(&request["startable"]).map(String::from).collect();
    let next = text(&request["next_profile"]);
    if action == Op::Switch {
        ensure!(next != profile, "already active");
        return switch_locked(&mut station, &profile, next);
    }
    if action == Op::Bind {
        let snapshot = execute_locked(
            &mut station,
            WorkspaceCommand {
                profile: &profile,
                operation: Op::Observe,
                names: &[],
                task: None,
                log_offset: 0,
            },
            Access::Local(None),
        )?;
        let row = items(&snapshot["services"])
            .find(|r| r["name"] == targets[0])
            .context("missing resource")?;
        ensure!(
            row["state"] != workspaces::ResourceState::Running.as_ref(),
            "stop the resource before rebinding"
        );
    }
    let task = request["task"].as_str();
    let binding = serde_json::from_value(request["binding"].clone())?;
    ensure!(action != Op::Status, "unsupported write");
    let base = if action == Op::Start { Op::Up } else { action };
    let op = WorkspaceCommand::operation(base, false, request["no_deps"] == true)?;
    let selected = if matches!(op, Op::Profile | Op::Placement) {
        next
    } else {
        &profile
    };
    let mut result = execute_locked(
        &mut station,
        WorkspaceCommand {
            profile: selected,
            operation: op,
            names: &targets,
            task,
            log_offset: serde_json::from_value(request["log_offset"].clone())?,
        },
        Access::Portal(binding, &startable),
    )?;
    if action == Op::Bind || action == Op::Profile {
        result = json!({"ok":true,"profile":station.profile});
    }
    Ok(result)
}
