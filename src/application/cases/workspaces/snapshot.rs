mod check;
mod event;
mod event_queue;
mod flight;
mod health_cache;
mod health_updates;
mod hosts;
mod probe_key;
mod stream;
use super::session::Session;
use infrastructure::{environment::expand, progress, runtime::DockerSnapshot};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::{sync::Mutex, thread};
use workspaces::ControlMethod;
use workspaces::Diagnostic;
use workspaces::Operation as Op;
use workspaces::ResourceKind;
use workspaces::{Health, ResourceState};
use workspaces::{Resource, fields, strings, text};

impl<'a> Session<'a> {
    pub(super) fn task_operations(&self, status: &mut Value) {
        for row in status["services"].as_array_mut().into_iter().flatten() {
            if let Ok(r) = self.env.ws.get(text(&row["name"])) {
                let tasks = &r.placement.control["actions"];
                for task in row["actions"].as_array_mut().into_iter().flatten() {
                    task["operation"] = tasks[text(&task["id"])]["operation"].clone();
                }
            }
        }
    }
    pub(super) fn status(&self, profile: &str, probe: bool, defer: bool) -> Value {
        let ws = self.env.ws;
        let doc = self.env.doc;
        let profiles = fields(&doc["profiles"])
            .map(|(id, p)| json!({"id":id,"name":p["name"].as_str().unwrap_or(id),"scope":p["scope"].as_str().unwrap_or(text(&doc["scopes"]["default"]))}))
            .collect::<Vec<_>>();
        let workspace = expand(text(&doc["name"]), &self.public).unwrap_or_default();
        let scopes = fields(&doc["scopes"]["registry"]).map(|(id,s)| json!({
            "id":id, "name":s["name"].as_str().unwrap_or(id),"type":s["type"],"read_only":s["read_only"]!=false
        })).collect::<Vec<_>>();
        let mut services = self.rows(false, probe, defer);
        if probe {
            self.dependencies(&mut services);
        } else {
            for row in &mut services {
                row["pending_dependencies"] = json!([]);
            }
        }
        json!({
            "workspace":workspace,"scopes":scopes,"tags":doc["tags"],
            "target":ws.scope, "default_scope":doc["scopes"]["default"], "remote":false, "profiles":profiles, "profile":profile,
            "default_profile":doc["default_profile"],
            "services":services, "preview":self.station.preview, "mode":self.station.mode
        })
    }

    pub(super) fn dependencies(&self, services: &mut [Value]) {
        let ws = self.env.ws;
        // Reuse the same observations as the status badges, without extra probes.
        let states = services
            .iter()
            .map(|row| {
                (
                    text(&row["name"]),
                    (
                        text(&row["state"])
                            .parse()
                            .unwrap_or(ResourceState::Unknown),
                        text(&row["health"]).parse().unwrap_or(Health::Unhealthy),
                    ),
                )
            })
            .collect();
        let pending = ws
            .resources
            .values()
            .map(|r| ws.pending_dependencies(r, &states))
            .collect::<Vec<_>>();
        for (row, missing) in services.iter_mut().zip(pending) {
            row["pending_dependencies"] = json!(missing);
        }
    }

    pub(super) fn rows(&self, publishing: bool, probe: bool, defer: bool) -> Vec<Value> {
        const MAX_PROBES: usize = 8;
        let resources = self
            .env
            .ws
            .resources
            .values()
            .filter(|r| !publishing || !r.placement.remote);
        let snapshot = probe.then(DockerSnapshot::default);
        if !probe || self.station.preview || self.env.ws.resources.len() < 2 {
            return resources
                .map(|r| self.row(r, publishing, snapshot.as_ref(), defer))
                .collect();
        }
        // Legacy complete responses still parallelize blocking HTTP/TCP probes.
        let groups = if defer {
            self.groups(publishing)
        } else {
            resources
                .clone()
                .enumerate()
                .map(|item| vec![item])
                .collect()
        };
        let count = groups.len();
        let mut rows = vec![Value::Null; resources.count()];
        let jobs = Mutex::new(groups.into_iter());
        let output = Mutex::new(&mut rows);
        let worker = || loop {
            let job = jobs.lock().unwrap().next();
            let Some(group) = job else { break };
            for (index, resource) in group {
                let row = self.row(resource, publishing, snapshot.as_ref(), defer);
                output.lock().unwrap()[index] = row;
            }
        };
        thread::scope(|scope| {
            for _ in 1..count.min(MAX_PROBES) {
                if thread::Builder::new()
                    .spawn_scoped(scope, progress::inherit(worker))
                    .is_err()
                {
                    break;
                }
            }
            worker();
        });
        rows
    }

    fn row(
        &self,
        r: &'a Resource,
        publishing: bool,
        snapshot: Option<&DockerSnapshot>,
        defer: bool,
    ) -> Value {
        let mut variables = BTreeMap::new();
        let mut launch = Value::Null;
        let mut detail = String::new();
        let mut diagnostic = None;
        let preview = self.station.preview;
        let mut ssh = !r.placement.remote
            && (r.placement.control["connection"].is_string()
                || text(&r.placement.control["workspace"]).starts_with("ssh://"));
        let (state, health) = if preview {
            (ResourceState::Preview, Health::Unchecked)
        } else if snapshot.is_none() {
            (ResourceState::Unreported, Health::Unchecked)
        } else {
            (if r.placement.remote {
                self.env.peers.status(r)
            } else {
                self.runtime(r).and_then(|rt| {
                    ssh = rt.env.ssh.is_some();
                    if !publishing {
                        variables = self.launch_variables(r, &rt);
                        if !ssh {
                            launch = self.launch_settings(r, &rt);
                        }
                    }
                    rt.observation(snapshot, defer)
                })
            })
            .unwrap_or_else(|e| {
                detail = format!("{e:#}");
                diagnostic = Some(Diagnostic::from_error(&e));
                (ResourceState::Unknown, Health::Unchecked)
            })
        };
        let permissions = [Op::Up, Op::Stop, Op::Restart, Op::Logs]
            .into_iter()
            .filter(|a| {
                !preview
                    && (r.permits(a.permission())
                        || (r.placement.remote
                            && r.permits_remote(self.env.doc, a.permission())
                            && self.env.peers.resources.get(&r.name).is_some_and(|row| {
                                strings(&row["allowed"]).any(|op| op == a.permission().as_ref())
                            })))
            })
            .collect::<Vec<_>>();
        let tasks = fields(&r.placement.control["actions"])
            .filter(|(_, t)| r.permits_task(t))
            .map(|(id, t)| json!({"id":id,"name":t["name"].as_str().unwrap_or(id)}))
            .collect::<Vec<_>>();
        let endpoints = if r.placement.remote {
            self.env.peers.endpoints(r)
        } else {
            fields(&r.raw["endpoints"])
                .filter_map(|(key, v)| {
                    let field = if publishing && v.get("public_url").is_some() {
                        "public_url"
                    } else {
                        "url"
                    };
                    let url = expand(text(&v[field]), &self.public).ok()?;
                    if url.is_empty() {
                        return None;
                    }

                    (!url.contains('@') && !url.contains("${"))
                        .then_some((key.clone(), url.to_owned()))
                })
                .collect()
        };
        let controls = ["local", "command", "compose"]
            .into_iter()
            .filter(|m| !r.raw["control"][*m].is_null())
            .collect::<Vec<_>>();
        let ports = endpoints
            .values()
            .filter_map(|url| {
                url.rsplit_once(':')?
                    .1
                    .split('/')
                    .next()?
                    .parse::<u16>()
                    .ok()
            })
            .map(|n| n.to_string())
            .collect::<BTreeSet<_>>();
        let deps = r
            .dependencies
            .iter()
            .map(|d| &d.name)
            .collect::<BTreeSet<_>>();
        let urls = r.raw["urls"]
            .as_str()
            .into_iter()
            .chain(strings(&r.raw["urls"]))
            .filter_map(|value| {
                let url = expand(value, &self.public).ok()?;
                ((url.starts_with("http://") || url.starts_with("https://"))
                    && !url.contains("${")
                    && !url.contains('@'))
                .then_some(url)
            })
            .collect::<Vec<_>>();
        json!({
            "launch":launch, "variables":variables, "compose_services":if !r.placement.remote && r.placement.method==ControlMethod::Compose{strings(&r.placement.control["services"]).collect::<Vec<_>>()}else{vec![]},
            "profile_scope":r.placement.profile_scope, "profile_control":r.placement.profile_method,
            "binding":r.binding, "controls":controls,"endpoints":endpoints,"icon":r.raw["icon"],
            "name":r.name, "title":r.raw["name"], "description":r.raw["description"],
            "tags":strings(&r.raw["tags"]).collect::<Vec<_>>(),
            "kind":if r.kind==ResourceKind::Services{workspaces::DisplayKind::App}else{workspaces::DisplayKind::Docker},
            "state":state, "health":health, "detail":detail, "diagnostic":diagnostic, "ports":ports, "urls":urls,
            "dependencies":deps, "links":r.links.iter().filter(|id| !deps.contains(id)).collect::<Vec<_>>(), "scope":r.placement.scope, "control":r.placement.method.published(r.placement.remote),
            "stack_start":!publishing && r.placement.method != ControlMethod::Command && r.raw["autostart"] != false,
            "ssh":ssh && !publishing,
            "connection":if r.placement.remote{Value::Null}else{r.placement.control["connection"].clone()},
            "readonly":preview || (r.placement.readonly && !permissions.iter().any(|a|*a!=Op::Logs)), "allowed":permissions, "actions":tasks
        })
    }
}
