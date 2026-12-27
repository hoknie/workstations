use super::super::{report::Report, types::dependency_plan::DependencyPlan};
use super::step::Step;
use anyhow::{Result, bail, ensure};
use infrastructure::{
    environment::{ContextEnv, Vars},
    progress,
    runtime::{Runtime, StartOutcome},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, RwLock},
};
use workspaces::{ControlMethod, Diagnostic, Health, Operation as Op, Readiness, Stage};

pub(in crate::cases::workspaces) struct Execution<'a> {
    pub env: &'a ContextEnv<'a>,
    pub plan: &'a DependencyPlan,
    pub reused: BTreeSet<String>,
    pub runners: BTreeMap<String, RwLock<Runtime<'a>>>,
    pub database_env: Mutex<BTreeMap<String, Vars>>,
    pub unavailable: Mutex<BTreeSet<String>>,
    pub launched: Mutex<BTreeSet<String>>,
}
impl Execution<'_> {
    pub(in crate::cases::workspaces) fn run(
        &self,
        op: Op,
        lines: &mut Report,
        limit: Option<std::num::NonZeroUsize>,
    ) -> Result<()> {
        let graph = Step::graph(self.env.ws, self.plan, op)?;
        let result = self.schedule(graph, limit, |step| {
            progress::check()?;
            let mut report = Report::default();
            match step {
                Step::Stop(index) => {
                    let n = &self.plan.order[index];
                    progress::emit(n, Stage::Stopping, Diagnostic::stopping());
                    self.runners[n].read().unwrap().stop().inspect_err(|e| {
                        progress::emit(n, Stage::Failed, Diagnostic::from_error(e))
                    })?;
                    progress::emit(n, Stage::Stopped, Diagnostic::stopped());
                    report.record(n, Diagnostic::outcome_stopped());
                }
                Step::Start(index) => self.start(&self.plan.order[index], &mut report)?,
            }
            Ok(report)
        });
        if progress::cancelled() {
            let mut failures = Vec::new();
            progress::cleanup(|| {
                for name in self
                    .plan
                    .order
                    .iter()
                    .rev()
                    .filter(|n| self.launched.lock().unwrap().contains(*n))
                {
                    if !progress::owns_cleanup(name) {
                        continue;
                    }
                    progress::emit(name, Stage::Stopping, Diagnostic::cancelling_startup());
                    let stop = self.runners[name].read().unwrap().stop();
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

        for report in result? {
            lines.append(report);
        }
        Ok(())
    }

    fn start(&self, name: &str, lines: &mut Report) -> Result<()> {
        let Some(runner) = self.runners.get(name) else {
            return Ok(());
        };
        let mut rt = runner.write().unwrap();
        if rt.r.placement.readonly {
            return Ok(());
        }
        // Apply newly provisioned credentials before migration hooks.
        if let Some(vars) = self.database_env.lock().unwrap().remove(name)
            && rt.env.ssh.is_none()
        {
            for (key, value) in vars {
                let effective = rt.env.child.entry(key.clone()).or_insert(value).clone();
                rt.env.vars.insert(key, effective);
            }
        }
        let result = (|| -> Result<StartOutcome> {
            self.wait(&rt)?;
            progress::check()?;
            progress::emit(name, Stage::Starting, Diagnostic::starting());
            if progress::active() && rt.r.permits(Op::Stop) && !rt.any_running()? {
                self.launched.lock().unwrap().insert(name.to_owned());
            }
            progress::check()?;
            let outcome = rt.start(!self.plan.roots.iter().any(|n| n == name))?;
            if rt.r.placement.control["provision_postgres"].is_object() {
                *self.database_env.lock().unwrap() =
                    rt.postgres_environment(self.env.root, self.env.ws, None)?;
            }
            Ok(outcome)
        })();
        match result {
            Ok(msg) => {
                if rt.r.placement.method == ControlMethod::Command {
                    progress::emit(name, Stage::Done, Diagnostic::command_completed());
                } else {
                    progress::emit(name, Stage::Running, Diagnostic::started());
                }
                match msg {
                    StartOutcome::Started => lines.record(name, Diagnostic::outcome_started()),
                    StartOutcome::AlreadyRunning => {
                        lines.record(name, Diagnostic::already_running())
                    }
                    StartOutcome::Output(text) => lines.raw(name, text),
                }
            }
            Err(_) if !self.plan.required.contains(name) => {
                progress::emit(name, Stage::Failed, Diagnostic::optional_failed());
                self.unavailable.lock().unwrap().insert(name.to_owned());
                lines.record(name, Diagnostic::outcome_optional_failed());
            }
            Err(e) => {
                progress::emit(name, Stage::Failed, Diagnostic::from_error(&e));
                return Err(e);
            }
        }

        Ok(())
    }
    fn wait(&self, rt: &Runtime<'_>) -> Result<()> {
        let name = &rt.r.name;
        let plan = self.plan;
        let ws = self.env.ws;
        let mut dependencies =
            rt.r.dependencies
                .iter()
                .filter(|d| !plan.standalone || plan.required.contains(&d.name))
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
            let Some(dep) = self
                .runners
                .get(&d.name)
                .filter(|_| !self.unavailable.lock().unwrap().contains(&d.name))
            else {
                if d.optional {
                    continue;
                }
                bail!(Diagnostic::dependency_unavailable(&d.name))
            };
            let dep = dep.read().unwrap();
            if progress::tracks_waits() {
                progress::waiting(
                    name,
                    progress::Wait {
                        kind: progress::WaitKind::Dependencies,
                        resources: vec![d.name.clone()],
                        limit: None,
                    },
                );
            }
            let condition = d.wait_condition(dep.r.placement.readonly);
            if let Err(e) = dep.wait(condition)
                && !d.optional
            {
                return Err(e);
            }
            if d.name == "i:postgres" && !dep.r.placement.readonly && !self.reused.contains(&d.name)
            {
                // Role and database creation share a PostgreSQL catalog.
                let _catalog = self.database_env.lock().unwrap();
                dep.provision_from_env(rt)?;
            }
        }
        Ok(())
    }
}
