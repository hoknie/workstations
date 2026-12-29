use super::{Session, health_cache::Probe, probe_key::ProbeKey};
use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};
use workspaces::{Resource, ResourceState};
impl<'a> Session<'a> {
    pub(super) fn reserve_health(
        &self,
        profile: &str,
        r: &'a Resource,
        row: &mut Value,
    ) -> Option<Probe> {
        let check = &r.raw["healthcheck"];
        let key = ProbeKey {
            root: self.station.paths.root.clone(),
            profile: profile.to_owned(),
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

        Probe::reserve(key, target, row)
    }
}
