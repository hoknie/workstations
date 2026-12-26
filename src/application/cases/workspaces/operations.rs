use super::{report::Report, session::Session};
use anyhow::{Context, Result, bail, ensure};
use infrastructure::progress;
use infrastructure::runtime::StartOutcome;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use workspaces::Diagnostic;
use workspaces::Stage;
use workspaces::{ControlMethod, Operation as Op};
use workspaces::{Health, Readiness, ResourceState};

impl<'a> Session<'a> {
    pub(super) fn run(
        &self,
        action: Op,
        names: &[String],
        task: Option<&str>,
        log_offset: u16,
    ) -> Result<Value> {
        let ws = self.env.ws;
        let mut op = action.permission();
        if op == Op::Action {
            let r = ws.get(&names[0])?;
            let t = &r.placement.control["actions"][task.context(Diagnostic::action_required())?];
            ensure!(r.permits_task(t), Diagnostic::action_forbidden());
            if let Some(builtin) = t["operation"].as_str() {
                op = builtin.parse().context(Diagnostic::action_forbidden())?
            } else {
                progress::emit(&r.name, Stage::Starting, Diagnostic::running_action());
                progress::check()?;
                let result = self.runtime(r)?.task(t);
                progress::check()?;
                match &result {
                    Ok(_) => progress::emit(&r.name, Stage::Done, Diagnostic::command_completed()),
                    Err(e) => progress::emit(&r.name, Stage::Failed, Diagnostic::from_error(e)),
                }
                return result.map(|output| json!({"output":output}));
            }
        }
        let roots: Vec<_> = if names.is_empty() {
            ws.resources
                .values()
                .filter(|r| {
                    r.placement.method != ControlMethod::Command
                        && r.permits(op)
                        && (op == Op::Stop || r.raw["autostart"] != false)
                })
                .map(|r| r.name.clone())
                .collect()
        } else {
            names
                .iter()
                .map(|n| Ok(ws.get(n)?.name.clone()))
                .collect::<Result<_>>()?
        };
        ensure!(!roots.is_empty(), Diagnostic::no_eligible_resources());
        for name in &roots {
            ensure!(
                ws.get(name)?.permits(op),
                Diagnostic::operation_denied(op).at(name)
            )
        }
        if op == Op::Logs {
            return self.runtime(ws.get(&roots[0])?)?.logs(log_offset);
        }
        // Keep dependency metadata available for endpoint interpolation.
        let standalone = matches!(action, Op::UpOnly | Op::RestartOnly);
        // Order selected dependencies before consumers, even for a partial group.
        let mut order = ws.order(&roots)?;
        if standalone || op == Op::Stop {
            order.retain(|n| roots.contains(n));
        }
        if op == Op::Stop && action != Op::ForceStop {
            for other in ws
                .resources
                .values()
                .filter(|r| !r.placement.remote && !roots.contains(&r.name))
            {
                if other.dependencies.iter().any(|d| roots.contains(&d.name))
                    && self.runtime(other)?.status()?.0 == ResourceState::Running
                {
                    bail!(Diagnostic::resource_in_use(&other.name))
                }
            }
        }
        let required = if standalone {
            roots.iter().cloned().collect()
        } else {
            ws.required(&roots)?
        };
        for name in &order {
            if roots.contains(name) {
                progress::emit(name, Stage::Queued, Diagnostic::queued());
            }
        }
        let mut lines = Report::default();
        let mut reused = BTreeSet::new();
        let mut runners = self.prepare_all(&order, &roots, &required, &mut lines, &mut reused)?;
        // Keep reused runtimes for readiness checks and endpoint expansion only.
        order.retain(|name| !reused.contains(name));
        let mut database_env = std::collections::BTreeMap::new();
        for name in &reused {
            let rt = &runners[name];
            if rt.r.placement.control["provision_postgres"].is_object() {
                database_env = rt.postgres_environment(self.env.root, ws, Some(&order))?;
            }
        }
        if matches!(op, Op::Stop | Op::Restart) {
            for n in order.iter().rev().filter(|n| roots.contains(n)) {
                progress::check()?;
                progress::emit(n, Stage::Stopping, Diagnostic::stopping());
                runners[n]
                    .stop()
                    .inspect_err(|e| progress::emit(n, Stage::Failed, Diagnostic::from_error(e)))?;
                progress::emit(n, Stage::Stopped, Diagnostic::stopped());
                lines.record(n, Diagnostic::outcome_stopped());
            }
        }
        if op == Op::Stop {
            return Ok(lines.finish());
        }
        let mut launched = Vec::new();
        let mut unavailable = BTreeSet::new();
        let result = (|| -> Result<()> {
            for name in &order {
                progress::check()?;
                // PostgreSQL provisions credentials after prepare_all. Apply them
                // before the first migration hook, preserving explicit overrides.
                if let Some(vars) = database_env.remove(name)
                    && let Some(rt) = runners.get_mut(name)
                    && rt.env.ssh.is_none()
                {
                    for (key, value) in vars {
                        let effective = rt.env.child.entry(key.clone()).or_insert(value);
                        rt.env.vars.insert(key, effective.clone());
                    }
                }
                let Some(rt) = runners.get(name) else {
                    continue;
                };
                if rt.r.placement.readonly {
                    continue;
                }
                let mut start = || -> Result<StartOutcome> {
                    let mut dependencies =
                        rt.r.dependencies
                            .iter()
                            .filter(|d| !standalone || required.contains(&d.name))
                            .peekable();
                    if dependencies.peek().is_some() {
                        progress::emit(name, Stage::Waiting, Diagnostic::checking_dependencies());
                    }
                    for d in dependencies {
                        if ws.get(&d.name)?.placement.remote {
                            if !d.optional && d.condition == Readiness::Healthy {
                                ensure!(
                                    self.env.peers.status(ws.get(&d.name)?)?.1 == Health::Healthy,
                                    Diagnostic::dependency_unhealthy(&d.name)
                                )
                            }
                            continue;
                        }
                        let Some(dep) = runners
                            .get(&d.name)
                            .filter(|_| !unavailable.contains(&d.name))
                        else {
                            if d.optional {
                                continue;
                            }
                            bail!(Diagnostic::dependency_unavailable(&d.name))
                        };
                        let condition = d.wait_condition(dep.r.placement.readonly);
                        if let Err(e) = dep.wait(condition)
                            && !d.optional
                        {
                            return Err(e);
                        }
                        if d.name == "i:postgres"
                            && !dep.r.placement.readonly
                            && !reused.contains(&d.name)
                        {
                            dep.provision_from_env(rt)?;
                        }
                    }
                    progress::check()?;
                    progress::emit(name, Stage::Starting, Diagnostic::starting());
                    if progress::active() && rt.r.permits(Op::Stop) && !rt.any_running()? {
                        launched.push(name);
                    }
                    progress::check()?;
                    let outcome = rt.start(!roots.contains(name))?;
                    if rt.r.placement.control["provision_postgres"].is_object() {
                        database_env = rt.postgres_environment(self.env.root, ws, None)?;
                    }
                    Ok(outcome)
                };
                match start() {
                    Ok(msg) => {
                        if rt.r.placement.method == ControlMethod::Command {
                            progress::emit(name, Stage::Done, Diagnostic::command_completed());
                        } else {
                            progress::emit(name, Stage::Running, Diagnostic::started());
                        }
                        match msg {
                            StartOutcome::Started => {
                                lines.record(name, Diagnostic::outcome_started())
                            }
                            StartOutcome::AlreadyRunning => {
                                lines.record(name, Diagnostic::already_running())
                            }
                            StartOutcome::Output(text) => lines.raw(name, text),
                        }
                    }
                    Err(_) if !required.contains(name) => {
                        progress::emit(name, Stage::Failed, Diagnostic::optional_failed());
                        unavailable.insert(name.clone());
                        lines.record(name, Diagnostic::outcome_optional_failed());
                    }
                    Err(e) => {
                        progress::emit(name, Stage::Failed, Diagnostic::from_error(&e));
                        return Err(e);
                    }
                }
            }
            progress::check()
        })();
        if progress::cancelled() {
            let mut failures = Vec::new();
            progress::cleanup(|| {
                for name in launched.into_iter().rev() {
                    progress::emit(name, Stage::Stopping, Diagnostic::cancelling_startup());
                    let stop = runners[name].stop();
                    match stop {
                        Ok(_) => {
                            progress::emit(name, Stage::Cancelled, Diagnostic::startup_cancelled())
                        }
                        Err(e) => {
                            progress::emit(name, Stage::Failed, Diagnostic::from_error(&e));
                            failures.push(name.clone());
                        }
                    }
                }
            });
            ensure!(
                failures.is_empty(),
                Diagnostic::cleanup_failed(failures.join(", "))
            );
            bail!(Diagnostic::startup_cancelled());
        }
        result?;
        Ok(lines.finish())
    }
}
