use super::{report::Report, session::Session};
use anyhow::{Result, ensure};
use infrastructure::{progress, runtime::Runtime};
use std::collections::{BTreeMap, BTreeSet};
use workspaces::{Diagnostic, Resource, fields};

impl<'a> Session<'a> {
    fn prepare(&self, r: &'a Resource, dependency: bool) -> Result<Runtime<'a>> {
        if dependency && !r.placement.readonly {
            ensure!(
                r.permits("start"),
                Diagnostic::operation_denied("start").at(&r.name)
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
            rt.wait("available")?
        }
        Ok(rt)
    }
    pub(super) fn prepare_all(
        &self,
        order: &[String],
        roots: &[String],
        required: &BTreeSet<String>,
        lines: &mut Report,
        reused: &mut BTreeSet<String>,
    ) -> Result<BTreeMap<String, Runtime<'a>>> {
        let ws = self.env.ws;
        let mut runners = BTreeMap::new();
        for name in order {
            progress::check()?;
            let dependency = !roots.contains(name);
            if !dependency {
                progress::emit(name, "preparing", Diagnostic::checking_settings());
            }
            let resource = ws.get(name)?;
            if resource.placement.remote {
                if required.contains(name) {
                    let (state, health) = self.env.peers.status(resource)?;
                    ensure!(
                        state == "running" && matches!(health, "" | "healthy"),
                        Diagnostic::remote_dependency_unavailable().at(name)
                    );
                    let published = self.env.peers.endpoints(resource);
                    ensure!(
                        fields(&resource.raw["endpoints"])
                            .all(|(key, _)| published.contains_key(key)),
                        Diagnostic::remote_endpoint_missing().at(name)
                    );
                }
                progress::emit(name, "done", Diagnostic::remote_verified());
                continue;
            }
            let prepared = self.prepare(resource, dependency).and_then(|rt| {
                if dependency && !resource.placement.readonly {
                    if rt.fully_running()? {
                        reused.insert(name.clone());
                    } else {
                        progress::emit(name, "queued", Diagnostic::queued());
                    }
                }
                Ok(rt)
            });
            match prepared {
                Ok(rt) => {
                    if rt.r.placement.readonly {
                        progress::emit(name, "done", Diagnostic::resource_available());
                    }
                    runners.insert(name.clone(), rt);
                }
                Err(_) if !required.contains(name) => {
                    progress::emit(name, "failed", Diagnostic::optional_unavailable());
                    lines.record(name, Diagnostic::outcome_optional_unavailable())
                }
                Err(e) => {
                    progress::emit(name, "failed", Diagnostic::from_error(&e));
                    return Err(e);
                }
            }
        }
        Ok(runners)
    }
}
