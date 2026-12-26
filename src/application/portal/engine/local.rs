use super::{directory::describe, target::names};
use crate::cases::workspaces::{Access, execute_locked, switch_locked};
use anyhow::{Context, Result, ensure};
use infrastructure::providers::application_state::ApplicationState;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};
use workspaces::Operation as Op;
use workspaces::{items, strings, text};

pub(super) fn load(entry: &Value) -> Result<ApplicationState> {
    let path = Path::new(entry["path"].as_str().context("workspace missing")?);
    ensure!(path == path.canonicalize()?, "workspace must be relinked");
    ApplicationState::load(
        path,
        None,
        entry["mode"].as_str().unwrap_or("development").into(),
        Default::default(),
    )
}

pub(super) fn read(path: &Value, action: &str) -> Result<Value> {
    let mut station = load(path)?;
    if action == "describe" {
        return describe(&station);
    }
    ensure!(action == Op::Status.as_ref(), "unknown read");
    let profile = station.profile.clone();
    execute_locked(
        &mut station,
        &profile,
        "observe",
        &[],
        None,
        Access::Portal(None, &BTreeSet::new()),
        0,
    )
}

pub(super) fn perform(entry: &Value, request: &Value) -> Result<Value> {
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
            &profile,
            "observe",
            &[],
            None,
            Access::Local(None),
            0,
        )?;
        let row = items(&snapshot["services"])
            .find(|r| r["name"] == targets[0])
            .context("missing resource")?;
        ensure!(
            row["state"] != "running",
            "stop the resource before rebinding"
        );
    }
    let task = request["task"].as_str();
    let binding = serde_json::from_value(request["binding"].clone())?;
    let op = match (action, request["no_deps"] == true) {
        (Op::Start, true) => "up_only",
        (Op::Start, false) => "up",
        (Op::Restart, true) => "restart_only",
        (Op::Status, _) => anyhow::bail!("unsupported write"),
        _ => action.as_ref(),
    };
    let selected = if matches!(op, "profile" | "placement") {
        next
    } else {
        &profile
    };
    let mut result = execute_locked(
        &mut station,
        selected,
        op,
        &targets,
        task,
        Access::Portal(binding, &startable),
        serde_json::from_value(request["log_offset"].clone())?,
    )?;
    if action == Op::Bind || action == Op::Profile {
        result = json!({"ok":true,"profile":station.profile});
    }
    Ok(result)
}
