use super::{ResourceRequest, access::Access, execution::execute_locked};
use anyhow::{Result, ensure};
use infrastructure::progress;
use infrastructure::providers::application_state::ApplicationState;
use serde_json::{Value, json};
use workspaces::Diagnostic;
use workspaces::{Workspace, dto::selection::Binding, storage::selection::SelectionStore, text};

pub fn execute(
    station: &mut ApplicationState,
    profile: &str,
    action: &str,
    names: &[String],
    task: Option<&str>,
    binding: Option<Binding>,
    log_offset: u16,
) -> Result<Value> {
    let _lock = if action
        .parse::<workspaces::Operation>()
        .is_ok_and(workspaces::Operation::is_read)
    {
        None
    } else {
        station.lock()?
    };
    execute_locked(
        station,
        profile,
        action,
        names,
        task,
        Access::Local(binding),
        log_offset,
    )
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
    Workspace::selected(&station.config, to, &station.mode, &station.store.load()?)?;
    let stopped = execute_locked(station, from, "down", &[], None, Access::Local(None), 0)
        .map_err(|e| Diagnostic::stack_stop_failed().caused_by(&e))?;
    progress::check()?;
    execute_locked(station, to, "profile", &[], None, Access::Local(None), 0)?;
    let started = execute_locked(station, to, "up", &[], None, Access::Local(None), 0)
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
    ensure!(
        action
            .parse::<workspaces::Operation>()
            .is_ok_and(workspaces::Operation::is_peer)
            && (log_offset == 0 || action == "logs"),
        Diagnostic::access_denied()
    );
    let _lock = if action == "logs" {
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
        grants.get(&resource).is_some_and(|g| g.contains(&action)),
        Diagnostic::access_denied()
    );
    let profile = station.profile.clone();
    let op = if action == "start" { "up" } else { &action };
    let data = execute_locked(
        station,
        &profile,
        op,
        &[resource],
        None,
        Access::Peer(&instance),
        log_offset,
    )?;
    if action == "logs" {
        Ok(data)
    } else {
        Ok(json!({"ok":true}))
    }
}
