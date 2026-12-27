use super::resource::{Dependency, Resource};
use crate::Diagnostic;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub use super::{
    validation::validate,
    values::{fields, items, merge, strings, text},
};

pub struct Workspace {
    pub resources: BTreeMap<String, Resource>,
    pub profile: Value,
    pub scope: String,
}

impl Workspace {
    pub fn resolve(doc: &Value, profile: &str, mode: crate::RunMode) -> Result<Self> {
        crate::transfers::selection::Selection::default().resolve_workspace(doc, profile, mode)
    }
    pub fn get(&self, name: &str) -> Result<&Resource> {
        self.resources
            .get(name)
            .or_else(|| self.resources.get(&format!("i:{name}")))
            .with_context(|| Diagnostic::unknown_resource(name))
    }

    pub fn pending_dependencies<'a>(
        &'a self,
        root: &'a Resource,
        states: &BTreeMap<&str, (crate::ResourceState, crate::Health)>,
    ) -> BTreeSet<&'a str> {
        let mut pending = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut stack = vec![root];
        while let Some(r) = stack.pop() {
            if r.placement.remote || r.placement.readonly || !seen.insert(&r.name) {
                continue;
            }
            for dep in r.dependencies.iter().filter(|d| !d.optional) {
                let target = &self.resources[&dep.name];
                let (state, health) = states
                    .get(dep.name.as_str())
                    .copied()
                    .unwrap_or((crate::ResourceState::Unknown, crate::Health::Unchecked));
                let external = target.placement.remote || target.placement.readonly;
                if (external && !Dependency::satisfied(crate::Readiness::Available, state, health))
                    || !Dependency::satisfied(dep.wait_condition(external), state, health)
                {
                    pending.insert(dep.name.as_str());
                }
                stack.push(target);
            }
        }
        pending
    }

    pub fn required(&self, roots: &[String]) -> Result<BTreeSet<String>> {
        let mut required: BTreeSet<_> = roots.iter().cloned().collect();
        for name in self.order(roots)?.into_iter().rev() {
            let r = self.get(&name)?;
            if required.contains(&name) && !r.placement.readonly {
                required.extend(
                    r.dependencies
                        .iter()
                        .filter(|d| !d.optional)
                        .map(|d| d.name.clone()),
                );
            }
        }
        Ok(required)
    }

    pub fn order(&self, roots: &[String]) -> Result<Vec<String>> {
        let mut out = vec![];
        let mut visiting = BTreeSet::new();
        for name in roots {
            self.visit(name, &mut visiting, &mut out, false)?
        }
        Ok(out)
    }

    pub(super) fn visit(
        &self,
        name: &str,
        visiting: &mut BTreeSet<String>,
        out: &mut Vec<String>,
        validate_all: bool,
    ) -> Result<()> {
        let r = self.get(name)?;
        if out.contains(&r.name) {
            return Ok(());
        }
        if !visiting.insert(r.name.clone()) {
            bail!(Diagnostic::dependency_cycle(name))
        }
        if validate_all || (!r.placement.remote && !r.placement.readonly) {
            for dep in &r.dependencies {
                self.visit(&dep.name, visiting, out, validate_all)?
            }
        }
        visiting.remove(&r.name);
        out.push(r.name.clone());
        Ok(())
    }
}
