use super::{check::Check, probe_key::ProbeKey};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use workspaces::Health;

const INTERVAL: Duration = Duration::from_secs(10);

static CACHE: LazyLock<Mutex<HashMap<ProbeKey, Check>>> = LazyLock::new(Default::default);

pub(super) struct Probe {
    key: ProbeKey,
    generation: String,
}
impl Probe {
    pub(super) fn reserve(key: ProbeKey, target: Option<u64>, row: &mut Value) -> Option<Self> {
        let mut cache = CACHE.lock().unwrap();
        let Some(target) = target else {
            cache.remove(&key);
            return None;
        };
        let mut launch = false;
        let check = cache.entry(key.clone()).or_insert_with(|| {
            launch = true;
            Check::new(target)
        });
        if check.target != target {
            *check = Check::new(target);
            launch = true;
        } else if !check.pending && check.started.elapsed() >= INTERVAL {
            check.generation = uuid::Uuid::new_v4().to_string();
            check.started = Instant::now();
            check.pending = true;
            launch = true;
        }
        row["health_id"] = json!(check.generation);
        if let Some(health) = check.health {
            row["health"] = json!(health);
        }
        if check.pending {
            row["health_pending"] = json!(true);
        }
        launch.then(|| Self {
            key,
            generation: check.generation.clone(),
        })
    }

    pub(super) fn finish(&self, health: Health) {
        if let Some(check) = CACHE.lock().unwrap().get_mut(&self.key)
            && check.generation == self.generation
        {
            check.health = Some(health);
            check.pending = false;
        }
    }
    pub(super) fn prune() {
        CACHE
            .lock()
            .unwrap()
            .retain(|_, c| c.pending || c.started.elapsed() < Duration::from_secs(120));
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        let mut cache = CACHE.lock().unwrap();
        if cache
            .get(&self.key)
            .is_some_and(|c| c.pending && c.generation == self.generation)
        {
            cache.remove(&self.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_flight_refresh_and_stop_invalidation() {
        let key = ProbeKey {
            root: "test".into(),
            profile: String::new(),
            name: uuid::Uuid::new_v4().to_string(),
        };
        let mut first = json!({});
        let a = Probe::reserve(key.clone(), Some(1), &mut first).unwrap();
        let mut next = json!({});
        assert!(Probe::reserve(key.clone(), Some(1), &mut next).is_none());
        assert_eq!(next, first);
        a.finish(Health::Healthy);
        let mut cached = json!({});
        assert!(Probe::reserve(key.clone(), Some(1), &mut cached).is_none());
        assert_eq!(cached["health"], "healthy");
        assert!(cached.get("health_pending").is_none());
        CACHE.lock().unwrap().get_mut(&key).unwrap().started -= INTERVAL;
        let mut pending = json!({});
        let b = Probe::reserve(key.clone(), Some(1), &mut pending).unwrap();
        assert_eq!(pending["health"], "healthy");
        assert_ne!(pending["health_id"], first["health_id"]);
        assert!(Probe::reserve(key.clone(), None, &mut json!({})).is_none());
        let mut restarted = json!({});
        let _c = Probe::reserve(key.clone(), Some(1), &mut restarted).unwrap();
        b.finish(Health::Unhealthy);
        let mut latest = json!({});
        assert!(Probe::reserve(key, Some(1), &mut latest).is_none());
        assert_eq!(latest, restarted);
    }
}
