use super::parallel::Execution;
use super::{report::Report, session::Session};
use anyhow::{Context, Result, ensure};
use infrastructure::progress;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use workspaces::Diagnostic;
use workspaces::Stage;
use workspaces::{ControlMethod, Operation as Op};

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
        let mut plan = self.dependency_plan(roots, action, op)?;
        for name in &plan.order {
            if plan.roots.contains(name) {
                progress::emit(name, Stage::Queued, Diagnostic::queued());
            }
        }
        let mut lines = Report::default();
        let mut reused = BTreeSet::new();
        let runners = self.prepare_all(&plan, &mut lines, &mut reused)?;
        // Keep reused runtimes for readiness checks and endpoint expansion only.
        plan.order.retain(|name| !reused.contains(name));
        let mut database_env = std::collections::BTreeMap::new();
        for name in &reused {
            let rt = &runners[name];
            if rt.r.placement.control["provision_postgres"].is_object() {
                database_env = rt.postgres_environment(self.env.root, ws, Some(&plan.order))?;
            }
        }
        let execution = Execution {
            env: &self.env,
            plan: &plan,
            reused,
            runners: runners
                .into_iter()
                .map(|(n, rt)| (n, std::sync::RwLock::new(rt)))
                .collect(),
            database_env: database_env.into(),
            unavailable: Default::default(),
            launched: Default::default(),
        };
        execution.run(op, &mut lines, self.parallelism)?;
        Ok(lines.finish())
    }
}
