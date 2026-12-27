use super::{ResourceRequest, access::Access, execution::execute_locked};
use crate::cases::workspaces::WorkspaceCommand;
use anyhow::{Result, ensure};
use infrastructure::progress;
use infrastructure::providers::application_state::ApplicationState;
use serde_json::{Value, json};
use workspaces::Diagnostic;
use workspaces::Operation as Op;

use workspaces::{storage::selection::SelectionStore, text, transfers::selection::Binding};

pub fn execute(
    station: &mut ApplicationState,
    command: WorkspaceCommand<'_>,
    binding: Option<Binding>,
) -> Result<Value> {
    let _lock = if command.operation.is_read() {
        None
    } else {
        station.lock()?
    };
    execute_locked(station, command, Access::Local(binding))
}

pub fn switch_profile(station: &mut ApplicationState, from: &str, to: &str) -> Result<Value> {
    ensure!(!station.preview, Diagnostic::preview_read_only());
    ensure!(station.profile == from, Diagnostic::profile_changed());
    ensure!(from != to, Diagnostic::profile_selected());
    let _lock = station.lock()?;
    switch_locked(station, from, to)
}

pub(crate) fn switch_locked(station: &mut ApplicationState, from: &str, to: &str) -> Result<Value> {
    // Resolve the destination, including manual bindings, before stopping anything.
    station
        .store
        .load()?
        .resolve_workspace(&station.config, to, station.mode)?;
    let stopped = execute_locked(
        station,
        WorkspaceCommand {
            profile: from,
            operation: Op::Down,
            names: &[],
            task: None,
            log_offset: 0,
        },
        Access::Local(None),
    )
    .map_err(|e| Diagnostic::stack_stop_failed().caused_by(&e))?;
    progress::check()?;
    execute_locked(
        station,
        WorkspaceCommand {
            profile: to,
            operation: Op::Profile,
            names: &[],
            task: None,
            log_offset: 0,
        },
        Access::Local(None),
    )?;
    let started = execute_locked(
        station,
        WorkspaceCommand {
            profile: to,
            operation: Op::Up,
            names: &[],
            task: None,
            log_offset: 0,
        },
        Access::Local(None),
    )
    .map_err(|e| Diagnostic::stack_start_failed().caused_by(&e))?;
    let summary = workspaces::items(&stopped["summary"])
        .chain(workspaces::items(&started["summary"]))
        .collect::<Vec<_>>();
    Ok(
        json!({"summary":summary,"output":format!("{}\n{}",text(&stopped["output"]),text(&started["output"]))}),
    )
}

pub fn peer_operation(
    station: &mut ApplicationState,
    token: &str,
    request: ResourceRequest,
) -> Result<Value> {
    let ResourceRequest {
        resource,
        action,
        instance,
        log_offset,
        expected_profile,
    } = request;
    let action = action
        .parse::<Op>()
        .map_err(|_| Diagnostic::access_denied())?;
    ensure!(
        action.is_peer() && (log_offset == 0 || action == Op::Logs),
        Diagnostic::access_denied()
    );
    let _lock = if action == Op::Logs {
        None
    } else {
        station.lock()?
    };
    let grants = crate::cases::servers::authorize(station, token)?
        .ok_or_else(|| anyhow::anyhow!(Diagnostic::access_denied()))?;
    ensure!(
        expected_profile
            .as_ref()
            .is_none_or(|profile| *profile == station.profile),
        Diagnostic::access_denied()
    );
    ensure!(
        grants
            .get(&resource)
            .is_some_and(|g| g.contains(action.as_ref())),
        Diagnostic::access_denied()
    );
    let profile = station.profile.clone();
    let op = if action == Op::Start { Op::Up } else { action };
    let data = execute_locked(
        station,
        WorkspaceCommand {
            profile: &profile,
            operation: op,
            names: &[resource],
            task: None,
            log_offset,
        },
        Access::Peer(&instance),
    )?;
    if action == Op::Logs {
        Ok(data)
    } else {
        Ok(json!({"ok":true}))
    }
}
