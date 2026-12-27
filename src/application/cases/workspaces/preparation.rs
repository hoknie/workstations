use super::types::dependency_plan::DependencyPlan;
use super::{report::Report, session::Session};
use anyhow::{Result, bail, ensure};
use infrastructure::{progress, runtime::Runtime};
use std::collections::{BTreeMap, BTreeSet};
use workspaces::Operation as Op;
use workspaces::Stage;
use workspaces::{Diagnostic, Resource, fields};
use workspaces::{Health, Readiness, ResourceState};

impl<'a> Session<'a> {
    fn prepare(&self, r: &'a Resource, dependency: bool) -> Result<Runtime<'a>> {
        if dependency && !r.placement.readonly {
            ensure!(
                r.permits(Op::Start),
                Diagnostic::operation_denied(Op::Start).at(&r.name)
            )
        }
        let rt = self.runtime(r)?;
        if rt.env.ssh.is_none() {
            ensure!(
                rt.env.cwd.is_dir(),
                Diagnostic::missing_workspace(rt.env.cwd.to_string_lossy()).at(&r.name)
            )
        }
        if r.placement.readonly {
            rt.wait(Readiness::Available)?
        }
        Ok(rt)
    }
    pub(super) fn prepare_all(
        &self,
        plan: &DependencyPlan,
        lines: &mut Report,
        reused: &mut BTreeSet<String>,
    ) -> Result<BTreeMap<String, Runtime<'a>>> {
        let ws = self.env.ws;
        let mut runners = BTreeMap::new();
        for name in &plan.order {
            progress::check()?;
            let dependency = !plan.roots.contains(name);
            if !dependency {
                progress::emit(name, Stage::Preparing, Diagnostic::checking_settings());
            }
            let resource = ws.get(name)?;
            if resource.placement.remote {
                if plan.required.contains(name) {
                    let (state, health) = self.env.peers.status(resource)?;
                    ensure!(
                        state == ResourceState::Running
                            && matches!(health, Health::Unchecked | Health::Healthy),
                        Diagnostic::remote_dependency_unavailable().at(name)
                    );
                    let published = self.env.peers.endpoints(resource);
                    ensure!(
                        fields(&resource.raw["endpoints"])
                            .all(|(key, _)| published.contains_key(key)),
                        Diagnostic::remote_endpoint_missing().at(name)
                    );
                }
                progress::emit(name, Stage::Done, Diagnostic::remote_verified());
                continue;
            }
            let prepared = self.prepare(resource, dependency).and_then(|rt| {
                if dependency && !resource.placement.readonly {
                    if rt.fully_running()? {
                        reused.insert(name.clone());
                    } else {
                        progress::emit(name, Stage::Queued, Diagnostic::queued());
                    }
                }
                Ok(rt)
            });
            match prepared {
                Ok(rt) => {
                    if rt.r.placement.readonly {
                        progress::emit(name, Stage::Done, Diagnostic::resource_available());
                    }
                    runners.insert(name.clone(), rt);
                }
                Err(_) if !plan.required.contains(name) => {
                    progress::emit(name, Stage::Failed, Diagnostic::optional_unavailable());
                    lines.record(name, Diagnostic::outcome_optional_unavailable())
                }
                Err(e) => {
                    progress::emit(name, Stage::Failed, Diagnostic::from_error(&e));
                    return Err(e);
                }
            }
        }
        Ok(runners)
    }
}

impl Session<'_> {
    pub(in crate::cases::workspaces) fn dependency_plan(
        &self,
        roots: Vec<String>,
        action: Op,
        op: Op,
    ) -> Result<DependencyPlan> {
        let ws = self.env.ws;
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
        Ok(DependencyPlan {
            roots,
            order,
            required,
            standalone,
        })
    }
}
