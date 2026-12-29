use super::{Session, health_cache::Probe, probe_key::ProbeKey};
use infrastructure::progress;
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::{
    sync::{Mutex, mpsc},
    thread,
};
use workspaces::{Diagnostic, Health, ResourceState};

impl Session<'_> {
    // Send the container states first. Never wait for the slowest HTTP or TCP
    // endpoint before making the other completed observations available.
    pub(in crate::cases::workspaces) fn health_updates(
        &self,
        status: &mut Value,
        send: &dyn Fn(Value),
    ) {
        let profile = workspaces::text(&status["profile"]).to_owned();
        Probe::prune();
        let Some(rows) = status["services"].as_array_mut() else {
            return;
        };
        let mut jobs = Vec::new();
        for (i, (r, row)) in self
            .env
            .ws
            .resources
            .values()
            .zip(rows.iter_mut())
            .enumerate()
        {
            let check = &r.raw["healthcheck"];
            let key = ProbeKey {
                root: self.station.paths.root.clone(),
                profile: profile.clone(),
                name: r.name.clone(),
            };
            let target = (!r.placement.remote
                && row["state"] == ResourceState::Running.as_ref()
                && !check.is_null()
                && check["compose"] != true)
                .then(|| {
                    let mut hash = DefaultHasher::new();
                    check.hash(&mut hash);
                    r.placement.scope.hash(&mut hash);
                    r.placement.control.hash(&mut hash);
                    if let Ok(rt) = self.runtime(r) {
                        for value in [&check["http"]["url"], &check["tcp"]["host"]] {
                            if let Some(v) = value.as_str() {
                                infrastructure::environment::expand(v, &rt.env.vars)
                                    .ok()
                                    .hash(&mut hash);
                            }
                        }
                    }
                    hash.finish()
                });
            if let Some(probe) = Probe::reserve(key, target, row) {
                jobs.push((i, r, probe));
            }
        }
        self.dependencies(rows);
        let count = jobs.len();
        if count == 0 {
            return;
        }
        send(status.clone());
        let jobs = Mutex::new(jobs.into_iter());
        let (tx, rx) = mpsc::channel();
        thread::scope(|scope| {
            for _ in 0..count.min(8) {
                let tx = tx.clone();
                let queue = &jobs;
                scope.spawn(progress::inherit(move || {
                    loop {
                        let job = queue.lock().unwrap().next();
                        let Some((index, r, probe)) = job else { break };
                        let result = self.runtime(r).and_then(|rt| rt.check_health());
                        probe.finish(
                            result
                                .as_ref()
                                .map(|(_, health)| *health)
                                .unwrap_or(Health::Unchecked),
                        );
                        if tx.send((index, result)).is_err() {
                            break;
                        }
                    }
                }));
            }
            drop(tx);
            for (n, (index, result)) in rx.into_iter().enumerate() {
                let rows = status["services"].as_array_mut().unwrap();
                let row = &mut rows[index];
                row.as_object_mut().unwrap().remove("health_pending");
                let (state, health) = result.unwrap_or_else(|err| {
                    row["detail"] = json!(format!("{err:#}"));
                    row["diagnostic"] = json!(Diagnostic::from_error(&err));
                    (ResourceState::Unknown, Health::Unchecked)
                });
                row["state"] = json!(state);
                row["health"] = json!(health);
                self.dependencies(rows);
                if n + 1 < count {
                    send(status.clone());
                }
            }
        });
    }
}
