use super::super::types::dependency_plan::DependencyPlan;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use workspaces::{Operation as Op, Workspace};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Step {
    Stop(usize),
    Start(usize),
}

impl Step {
    pub(super) fn index(self) -> usize {
        match self {
            Self::Start(i) | Self::Stop(i) => i,
        }
    }
    // The vector also defines stable report order, independent of worker timing.
    pub(super) fn graph(
        ws: &Workspace,
        plan: &DependencyPlan,
        op: Op,
    ) -> Result<Vec<(Self, BTreeSet<Self>)>> {
        let mut steps = Vec::new();
        let mut edges = BTreeMap::<Self, BTreeSet<Self>>::new();
        let indices: BTreeMap<_, _> = plan.order.iter().enumerate().map(|(i, n)| (n, i)).collect();
        if matches!(op, Op::Stop | Op::Restart) {
            for (i, name) in plan.order.iter().enumerate().rev() {
                if plan.roots.contains(name) {
                    steps.push(Self::Stop(i));
                }
            }
        }
        for (i, name) in plan.order.iter().enumerate() {
            if op != Op::Stop {
                steps.push(Self::Start(i));
                if op == Op::Restart && plan.roots.contains(name) {
                    edges
                        .entry(Self::Start(i))
                        .or_default()
                        .insert(Self::Stop(i));
                }
            }
            // Include paths through reused or unselected intermediate dependencies.
            for dep in ws.order(std::slice::from_ref(name))? {
                let Some(&j) = indices.get(&dep) else {
                    continue;
                };
                if i == j {
                    continue;
                }
                if op != Op::Stop {
                    edges
                        .entry(Self::Start(i))
                        .or_default()
                        .insert(Self::Start(j));
                }
                if matches!(op, Op::Stop | Op::Restart)
                    && plan.roots.contains(name)
                    && plan.roots.contains(&dep)
                {
                    edges
                        .entry(Self::Stop(j))
                        .or_default()
                        .insert(Self::Stop(i));
                }
            }
        }
        Ok(steps
            .into_iter()
            .map(|s| (s, edges.remove(&s).unwrap_or_default()))
            .collect())
    }
}
