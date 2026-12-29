use super::{Session, flight::Flight};
use infrastructure::{environment::ContextEnv, peer::PeerSnapshot, runtime::DockerSnapshot};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::Arc};
use workspaces::{ControlMethod, Resource};

#[derive(Clone)]
pub(super) struct Host<'a> {
    pub members: Vec<(usize, &'a Resource)>,
    pub flight: Arc<Flight>,
    sources: Vec<Host<'a>>,
    primary: bool,
}

impl<'a> Session<'a> {
    pub(super) fn groups(&self, publishing: bool) -> Vec<Vec<(usize, &'a Resource)>> {
        let mut groups = BTreeMap::new();
        for (i, r) in self
            .env
            .ws
            .resources
            .values()
            .filter(|r| !publishing || !r.placement.remote)
            .enumerate()
        {
            let key = if r.placement.remote {
                vec![Some("peer".into()), Some(r.placement.scope.clone())]
            } else if r.placement.method == ControlMethod::Compose {
                match self.runtime(r) {
                    Ok(rt) => DockerSnapshot::endpoint(&rt),
                    Err(_) => vec![Some("unresolved".into()), Some(r.name.clone())],
                }
            } else {
                vec![Some("local".into())]
            };
            groups.entry(key).or_insert_with(Vec::new).push((i, r));
        }
        groups.into_values().collect()
    }

    pub(super) fn hosts(&self, status: &mut Value) -> Vec<Host<'a>> {
        let mut base = Sha256::new();
        // Peer credentials, resolved environment and selected bindings must never
        // share observations between different targets.
        base.update(self.env.root.as_os_str().as_encoded_bytes());
        base.update(
            serde_json::to_vec(&(self.env.doc, &status["profile"], self.env.global().ok()))
                .unwrap(),
        );
        let mut groups: Vec<_> = self
            .groups(false)
            .into_iter()
            .map(|members| {
                let mut digest = base.clone();
                for (i, r) in &members {
                    digest.update(
                        serde_json::to_vec(&(i, &r.name, &r.placement.scope, &r.placement.control))
                            .unwrap(),
                    );
                }
                let flight = Flight::acquire(digest.finalize().into());
                for (i, _) in &members {
                    status["services"][*i]["host_pending"] = json!(flight.id);
                }
                Host {
                    members,
                    flight,
                    sources: vec![],
                    primary: true,
                }
            })
            .collect();
        // Prioritize fresh work over callers joining an in-flight observation.
        groups.sort_by_key(|host| Arc::strong_count(&host.flight) > 1);
        let peers = groups
            .iter()
            .filter(|g| g.members[0].1.placement.remote)
            .cloned()
            .collect::<Vec<_>>();
        if peers.is_empty() {
            return groups;
        }
        let mut ready = Vec::new();
        let mut dependent = Vec::new();
        for mut host in groups {
            if !host.members[0].1.placement.remote {
                // Only resources that consume a peer URL need its snapshot.
                // Share the original Docker lookup even for delayed rows.
                let mut delayed = BTreeMap::new();
                host.members.retain(|&(i, r)| {
                    let sources = peers
                        .iter()
                        .filter(|p| {
                            r.dependencies
                                .iter()
                                .any(|d| p.members.iter().any(|(_, target)| target.name == d.name))
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    if sources.is_empty() {
                        return true;
                    }
                    let key = sources
                        .iter()
                        .map(|p| p.flight.id.clone())
                        .collect::<Vec<_>>();
                    delayed
                        .entry(key)
                        .or_insert_with(|| Host {
                            members: vec![],
                            flight: host.flight.clone(),
                            sources,
                            primary: false,
                        })
                        .members
                        .push((i, r));
                    false
                });
                dependent.extend(delayed.into_values());
            }
            if !host.members.is_empty() {
                ready.push(host);
            }
        }
        ready.extend(dependent);
        ready
    }

    pub(super) fn with_peers<'b>(&'b self, peers: &'b PeerSnapshot) -> Session<'b> {
        Session {
            env: ContextEnv { peers, ..self.env },
            station: self.station,
            public: self.public.clone(),
            parallelism: self.parallelism,
        }
    }
}
impl Host<'_> {
    fn peer(&self, session: &Session<'_>) -> &PeerSnapshot {
        self.flight.peer.get_or_init(|| {
            if !self.members[0].1.placement.remote {
                return PeerSnapshot::default();
            }
            let names = self
                .members
                .iter()
                .map(|(_, r)| r.name.clone())
                .collect::<Vec<_>>();
            PeerSnapshot::read(&session.env, &names, true)
        })
    }
    pub fn observe(&self, session: &Session<'_>) -> super::event::Event {
        let mut peers = self.peer(session).clone();
        for source in &self.sources {
            let data = source.peer(session);
            peers.resources.extend(data.resources.clone());
            peers.errors.extend(data.errors.clone());
        }
        let local = session.with_peers(&peers);
        let rows = self
            .members
            .iter()
            .map(|(i, r)| {
                let mut row = local.row(r, false, Some(&self.flight.docker), true);
                row["host_id"] = json!(self.flight.id);
                if r.placement.remote
                    && peers
                        .resources
                        .get(&r.name)
                        .is_some_and(|v| v["health_pending"] == true)
                {
                    row["health_pending"] = json!(true);
                }
                (*i, row)
            })
            .collect();
        if self.primary {
            self.flight.retire();
        }
        super::event::Event::Host(rows, Arc::new(peers))
    }
}
