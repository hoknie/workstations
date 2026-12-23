use anyhow::{Context, Result, bail, ensure};
use infrastructure::{
    environment::{ContextEnv, Vars, expand},
    providers::application_state::ApplicationState,
    runtime::{Runtime, StartOutcome},
};
use infrastructure::{peer::PeerSnapshot, progress};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hash, Hasher},
};
use workspaces::Diagnostic;
use workspaces::{
    Resource, Workspace, dto::selection::Binding, fields, storage::selection::SelectionStore,
    strings, text,
};

pub fn execute(
    station: &mut ApplicationState,
    profile: &str,
    action: &str,
    names: &[String],
    task: Option<&str>,
    binding: Option<Binding>,
    log_offset: u16,
) -> Result<Value> {
    let _lock = if action == "observe"
        || matches!(action, "logs" | "inspect" | "placement" | "variables")
    {
        None
    } else {
        station.lock()?
    };
    execute_locked(
        station,
        profile,
        action,
        names,
        task,
        Access::Local(binding),
        log_offset,
    )
}

pub fn switch_profile(station: &mut ApplicationState, from: &str, to: &str) -> Result<Value> {
    ensure!(!station.preview, Diagnostic::preview_read_only());
    ensure!(station.profile == from, Diagnostic::profile_changed());
    ensure!(from != to, Diagnostic::profile_selected());
    let _lock = station.lock()?;
    // Resolve the destination, including manual bindings, before stopping anything.
    Workspace::selected(&station.config, to, &station.mode, &station.store.load()?)?;
    let stopped = execute_locked(station, from, "down", &[], None, Access::Local(None), 0)
        .map_err(|e| Diagnostic::stack_stop_failed().caused_by(&e))?;
    progress::check()?;
    execute_locked(station, to, "profile", &[], None, Access::Local(None), 0)?;
    let started = execute_locked(station, to, "up", &[], None, Access::Local(None), 0)
        .map_err(|e| Diagnostic::stack_start_failed().caused_by(&e))?;
    let summary = workspaces::items(&stopped["summary"])
        .chain(workspaces::items(&started["summary"]))
        .collect::<Vec<_>>();
    Ok(
        json!({"summary":summary,"output":format!("{}\n{}",text(&stopped["output"]),text(&started["output"]))}),
    )
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceRequest {
    resource: String,
    action: String,
    #[serde(default)]
    instance: String,
    #[serde(default)]
    log_offset: u16,
}

enum Access<'a> {
    Local(Option<Binding>),
    Peer(&'a str),
}

pub fn peer_operation(
    station: &mut ApplicationState,
    token: &str,
    request: ResourceRequest,
) -> Result<Value> {
    let ResourceRequest {
        resource,
        action,
        instance,
        log_offset,
    } = request;
    ensure!(
        matches!(action.as_str(), "logs" | "start" | "stop" | "restart")
            && (log_offset == 0 || action == "logs"),
        Diagnostic::access_denied()
    );
    let _lock = if action == "logs" {
        None
    } else {
        station.lock()?
    };
    let grants = super::servers::authorize(station, token)?
        .ok_or_else(|| anyhow::anyhow!(Diagnostic::access_denied()))?;
    ensure!(
        grants.get(&resource).is_some_and(|g| g.contains(&action)),
        Diagnostic::access_denied()
    );
    let profile = station.profile.clone();
    let op = if action == "start" { "up" } else { &action };
    let data = execute_locked(
        station,
        &profile,
        op,
        &[resource],
        None,
        Access::Peer(&instance),
        log_offset,
    )?;
    if action == "logs" {
        Ok(data)
    } else {
        Ok(json!({"ok":true}))
    }
}

fn execute_locked(
    station: &mut ApplicationState,
    profile: &str,
    action: &str,
    names: &[String],
    task: Option<&str>,
    access: Access<'_>,
    log_offset: u16,
) -> Result<Value> {
    let (binding, peer) = match access {
        Access::Local(binding) => (binding, None),
        Access::Peer(instance) => (None, Some(instance)),
    };
    let observing = action == "observe";
    let action = if observing { "status" } else { action };
    match action {
        "status" | "down" | "profile" | "inspect" | "placement" => {
            ensure!(names.is_empty(), Diagnostic::unexpected_resources())
        }
        "logs" | "action" | "bind" | "variables" => {
            ensure!(names.len() == 1, Diagnostic::expected_resource())
        }
        "up" | "restart" | "stop" => {}
        _ => bail!(Diagnostic::unknown_action()),
    }
    ensure!(
        (action == "bind") == binding.is_some(),
        Diagnostic::invalid_binding()
    );
    ensure!(
        action == "variables" || (action == "action") == task.is_some(),
        Diagnostic::invalid_task()
    );
    let mut selection = station.store.load()?;
    let doc = &station.config;
    if let Some(binding) = binding {
        let base = Workspace::resolve(doc, profile, &station.mode)?;
        let name = base.get(&names[0])?.name.clone();
        selection.bind(profile, name, binding);
    }
    let mut ws = Workspace::selected(doc, profile, &station.mode, &selection)?;
    if peer.is_some() {
        let id = &names[0];
        ensure!(
            ws.resources.get(id).is_some_and(|r| !r.remote
                && r.method != "command"
                && r.permits(operation(action))),
            Diagnostic::access_denied()
        );
        // A grant covers one resource only. Dependencies must already be running.
        for r in ws.resources.values_mut() {
            if r.name != *id {
                r.readonly = true;
            } else if r.method == "compose" {
                r.control["include_dependencies"] = json!(false);
            }
        }
    }
    if action == "variables" {
        ensure!(
            !station.preview && profile == station.profile,
            Diagnostic::access_denied()
        );
        ensure!(!ws.get(&names[0])?.remote, Diagnostic::access_denied());
    }
    if action == "placement" {
        // Resolve bindings without probing endpoints or changing the saved selection.
        let resources = ws
            .resources
            .values()
            .map(|r| {
                json!({
                    "name":r.name, "scope":r.scope, "binding":r.binding.is_some(),
                    "control":if r.remote {"api"} else {&r.method},
                })
            })
            .collect::<Vec<_>>();
        return Ok(json!({"profile":profile,"resources":resources}));
    }
    // Keep the configured default implicit so future YAML changes take effect.
    let remembered = if profile == text(&doc["default_profile"]) {
        ""
    } else {
        profile
    };
    if matches!(action, "bind" | "profile")
        || (!observing && action == "status" && selection.profile != remembered)
    {
        selection.profile = remembered.into();
        station.store.save(selection)?;
        station.profile = profile.into();
    }
    if action == "profile" {
        return Ok(
            json!({"output":format!("Profile - {}",if profile.is_empty(){"default"}else{profile})}),
        );
    }
    let empty = PeerSnapshot::default();
    let mut vars = Vars::new();
    if !station.preview {
        let env = ContextEnv {
            root: &station.root,
            doc,
            ws: &ws,
            cli: &station.vars,
            peers: &empty,
        };
        vars = env.global()?;
        for r in ws.resources.values_mut() {
            if r.raw["autostart"].is_object() {
                let enabled = fields(&r.raw["autostart"])
                    .all(|(key, expected)| vars.get(key).map(String::as_str) == expected.as_str());
                r.raw["autostart"] = Value::Bool(enabled);
            }
            r.dependencies.retain(|dep| {
                dep.when_env
                    .iter()
                    .all(|(key, expected)| vars.get(key) == Some(expected))
            });
        }
    }
    let mut public = Vars::new();
    for (k, v) in fields(&doc["env"]["vars"]) {
        public.insert(k.clone(), text(v).to_owned());
    }
    // Configuring local visibility must never publish the manager environment.
    let global = &doc["env"];
    for key in strings(global.get("endpoint_vars").unwrap_or(&global["public"])) {
        if let Some(v) = vars.get(key) {
            public.insert(key.into(), v.clone());
        }
    }
    for key in strings(&global["private"]) {
        public.remove(key);
    }
    let base = ContextEnv {
        root: &station.root,
        doc,
        ws: &ws,
        cli: &station.vars,
        peers: &empty,
    };
    if let Some(expected) = peer {
        let scope = &doc["scopes"]["registry"][&ws.scope];
        ensure!(
            expected.is_empty() || expand(text(&scope["instance"]), &vars)? == expected,
            Diagnostic::access_denied()
        );
    } else if let [name] = names
        && matches!(action, "up" | "stop" | "restart" | "logs")
        && let Ok(r) = ws.get(name)
        && r.remote
    {
        ensure!(
            !station.preview && remote_allowed(&base, r, action),
            Diagnostic::operation_denied(action).at(name)
        );
        let result = infrastructure::peer::operate(&base, r, operation(action), log_offset)?;
        if action == "logs" {
            return Ok(result);
        }
        let mut report = Report::default();
        report.record(&r.name, Diagnostic::command_completed());
        return Ok(report.finish());
    }
    let peers = if peer.is_some()
        || station.preview
        || matches!(action, "inspect" | "stop" | "down" | "logs")
    {
        PeerSnapshot::default()
    } else {
        let targets = if matches!(action, "status" | "bind") {
            ws.resources.keys().cloned().collect()
        } else {
            let roots = if names.is_empty() {
                ws.resources
                    .values()
                    .filter(|r| !r.readonly && r.method != "command" && r.raw["autostart"] != false)
                    .map(|r| r.name.clone())
                    .collect()
            } else {
                names.to_vec()
            };
            ws.order(&roots)?
        };
        PeerSnapshot::collect(&base, &targets)
    };
    let env = ContextEnv {
        peers: &peers,
        ..base
    };
    let context = Session {
        env,
        station,
        public,
    };
    if action == "variables" {
        let row = ws.get(&names[0])?;
        let runtime = context.runtime(row)?;
        let sources = context.launch_sources(row);
        let child = &runtime.env.child;
        if let Some(key) = task {
            ensure!(
                sources.contains_key(key) && !visible(global, key),
                Diagnostic::access_denied()
            );
            let value = child.get(key).context(Diagnostic::access_denied())?;
            return Ok(json!({"value": value}));
        }
        let values = sources
            .keys()
            .filter(|key| visible(global, key))
            .filter_map(|key| Some((*key, child.get(*key)?)))
            .collect::<BTreeMap<_, _>>();
        return Ok(json!({"values":values}));
    }
    if action == "inspect" {
        ensure!(!station.preview, Diagnostic::preview_publication());
        let scope = &doc["scopes"]["registry"][&ws.scope];
        let instance = expand(text(&scope["instance"]), &context.env.global()?)?;
        let services = ws.resources.values().filter(|r|!r.remote).map(|r| {
            let row = context.row(r, true);
            json!({"allowed":if r.method=="command"{json!([])}else{row["allowed"].clone()},"name":row["name"],"kind":row["kind"],"state":row["state"],"health":row["health"],"endpoints":row["endpoints"]})
        }).collect::<Vec<_>>();
        return Ok(json!({"instance":instance,"services":services}));
    }
    if matches!(action, "bind" | "status") {
        return Ok(context.status(profile));
    }
    ensure!(!station.preview, Diagnostic::preview_read_only());
    context.run(action, names, task, log_offset)
}

// Keep terminal text and browser messages separate, including one-shot output.
#[derive(Default)]
struct Report {
    lines: Vec<String>,
    summary: Vec<Value>,
}

impl Report {
    fn record(&mut self, name: &str, message: Diagnostic) {
        self.lines.push(format!("{name} - {message}"));
        self.summary
            .push(json!({"resource":name,"message":message}));
    }

    fn raw(&mut self, name: &str, output: String) {
        self.lines.push(format!("{name} - {output}"));
        self.summary.push(json!({"resource":name,"output":output}));
    }

    fn finish(self) -> Value {
        json!({"output":self.lines.join("\n"), "summary":self.summary})
    }
}

struct Session<'a> {
    env: ContextEnv<'a>,
    station: &'a ApplicationState,
    public: Vars,
}
fn visible(env: &Value, key: &str) -> bool {
    !strings(&env["private"]).any(|k| k == key)
        && (env.get("public").is_none() || strings(&env["public"]).any(|k| k == key))
}

fn remote_allowed(env: &ContextEnv<'_>, r: &Resource, action: &str) -> bool {
    let control = &r.raw["control"];
    let method = operation(action);
    r.control["permissions"][method] != false
        && (action == "logs"
            || (env.doc["scopes"]["registry"][&r.scope]["read_only"] == false
                && control["immutable"] != true
                && control["read_only"] != true
                && r.control["immutable"] != true
                && r.control["read_only"] != true))
}

fn operation(action: &str) -> &str {
    match action {
        "up" => "start",
        "down" => "stop",
        other => other,
    }
}
fn task_allowed(r: &Resource, task: &Value) -> bool {
    if let Some(op) = task["operation"].as_str() {
        r.permits(op)
    } else {
        task["command"].is_string() && r.permits("exec")
    }
}
impl<'a> Session<'a> {
    fn runtime(&self, r: &'a Resource) -> Result<Runtime<'a>> {
        let mut hash = DefaultHasher::new();
        r.name.hash(&mut hash);
        let env = self
            .env
            .resolve(r)
            .map_err(|e| Diagnostic::from_error(&e).at(&r.name))?;
        ensure!(
            r.method != "local" || env.ssh.is_none(),
            Diagnostic::ssh_local_unsupported().at(&r.name)
        );
        Ok(Runtime {
            r,
            env,
            state: self.station.state.join(format!("{:016x}", hash.finish())),
        })
    }
    fn status(&self, profile: &str) -> Value {
        let ws = self.env.ws;
        let doc = self.env.doc;
        let profiles = fields(&doc["profiles"])
            .map(|(id, p)| json!({"id":id,"name":p["name"].as_str().unwrap_or(id),"scope":p["scope"].as_str().unwrap_or(text(&doc["scopes"]["default"]))}))
            .collect::<Vec<_>>();
        let workspace = expand(text(&doc["name"]), &self.public).unwrap_or_default();
        let scopes = fields(&doc["scopes"]["registry"]).map(|(id,s)| json!({
            "id":id, "name":s["name"].as_str().unwrap_or(id),"type":s["type"],"read_only":s["read_only"]!=false
        })).collect::<Vec<_>>();
        let services = ws
            .resources
            .values()
            .map(|r| self.row(r, false))
            .collect::<Vec<_>>();
        json!({
            "workspace":workspace,"scopes":scopes,"tags":doc["tags"],
            "target":ws.scope, "default_scope":doc["scopes"]["default"], "remote":false, "profiles":profiles, "profile":profile,
            "default_profile":doc["default_profile"],
            "services":services, "preview":self.station.preview, "mode":self.station.mode
        })
    }
    fn launch_sources(&self, r: &'a Resource) -> BTreeMap<&'a str, &'static str> {
        let global = &self.env.doc["env"];
        let control = &r.control["env"];
        let mut sources = BTreeMap::new();
        for key in strings(&control["inherit"]) {
            sources.insert(key, "inherited");
        }
        for (layer, source) in [
            (control, "control"),
            (&self.env.ws.profile["env"], "profile"),
            (global, "workspace"),
        ] {
            for (key, _) in fields(&layer["vars"]) {
                sources.insert(key.as_str(), source);
            }
        }
        for key in self.station.vars.keys() {
            sources.insert(key.as_str(), "cli");
        }
        sources
    }
    fn launch_variables(&self, r: &'a Resource, rt: &Runtime<'_>) -> BTreeMap<String, Value> {
        let global = &self.env.doc["env"];
        self.launch_sources(r)
            .into_iter()
            .filter_map(|(key, source)| {
                let raw = rt.env.child.get(key)?;
                let value = (global.get("public").is_some()
                    && visible(global, key)
                    && rt.displayable(key, raw))
                .then_some(raw);
                Some((key.to_owned(), json!({"source":source,"value":value})))
            })
            .collect()
    }
    fn launch_settings(&self, r: &Resource, rt: &Runtime<'_>) -> Value {
        let control = &r.control;
        let setting = |value: &Value, default: Value| json!({"value":if value.is_null(){default}else{value.clone()},"configured":!value.is_null()});
        let mut launch = json!({});
        let cwd = rt.env.cwd.to_string_lossy();
        if rt.displayable("workspace", &cwd) {
            launch["workspace"] =
                json!({"value":cwd,"configured":control.get("workspace").is_some()});
        }
        if let Some(path) = r.raw["source_dir"]
            .as_str()
            .and_then(|s| expand(s, &self.public).ok())
            .filter(|s| !s.is_empty() && !s.contains('$'))
        {
            let path = self.station.root.join(path);
            let path = path.to_string_lossy();
            if rt.displayable("source_dir", &path) {
                launch["source_dir"] = json!({"value":path,"configured":true});
            }
        }
        if r.method == "local" || r.method == "compose" {
            launch["autostart"] = setting(&r.raw["autostart"], json!(true));
            launch["wait_healthy"] = setting(&control["wait_healthy"], json!(false));
        }
        if r.method == "local" {
            launch["signal"] = setting(&control["stop"]["signal"], json!("SIGTERM"));
            launch["stop_timeout"] = setting(&control["stop"]["timeout"], json!("10s"));
        }
        let probe = &r.raw["healthcheck"];
        if !probe.is_null() {
            launch["healthcheck"] = json!({"value":if probe["compose"]==true{"Compose"}else if probe.get("http").is_some(){"HTTP"}else{"TCP"},"configured":true});
            launch["retries"] = setting(&probe["retries"], json!(5));
            launch["interval"] = setting(&probe["interval"], json!("1s"));
            if probe["compose"] != true {
                launch["timeout"] = setting(&probe["timeout"], json!("3s"));
            }
        }
        launch
    }
    fn row(&self, r: &'a Resource, publishing: bool) -> Value {
        let mut variables = BTreeMap::new();
        let mut launch = Value::Null;
        let mut detail = String::new();
        let mut diagnostic = None;
        let preview = self.station.preview;
        let mut ssh = !r.remote
            && (r.control["connection"].is_string()
                || text(&r.control["workspace"]).starts_with("ssh://"));
        let (state, health) = if preview {
            ("preview", "")
        } else {
            (if r.remote {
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
                    rt.status()
                })
            })
            .unwrap_or_else(|e| {
                detail = format!("{e:#}");
                diagnostic = Some(Diagnostic::from_error(&e));
                ("unknown", "")
            })
        };
        let permissions = ["up", "stop", "restart", "logs"]
            .into_iter()
            .filter(|a| {
                !preview
                    && (r.permits(operation(a))
                        || (r.remote
                            && remote_allowed(&self.env, r, a)
                            && self.env.peers.resources.get(&r.name).is_some_and(|row| {
                                strings(&row["allowed"]).any(|op| op == operation(a))
                            })))
            })
            .collect::<Vec<_>>();
        let tasks = fields(&r.control["actions"])
            .filter(|(_, t)| task_allowed(r, t))
            .map(|(id, t)| json!({"id":id,"name":t["name"].as_str().unwrap_or(id)}))
            .collect::<Vec<_>>();
        let endpoints = if r.remote {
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
        let links = fields(&r.raw["links"])
            .filter_map(|(k, v)| {
                let url = expand(text(v), &self.public).ok()?;
                ((url.starts_with("http://") || url.starts_with("https://"))
                    && !url.contains("${")
                    && !url.contains('@'))
                .then_some((k, url))
            })
            .collect::<BTreeMap<_, _>>();
        json!({
            "launch":launch, "variables":variables, "compose_services":if !r.remote && r.method=="compose"{strings(&r.control["services"]).collect::<Vec<_>>()}else{vec![]},
            "profile_scope":r.profile_scope, "profile_control":r.profile_method,
            "binding":r.binding, "controls":controls,"endpoints":endpoints,"icon":r.raw["icon"],
            "name":r.name, "title":r.raw["name"], "description":r.raw["description"],
            "tags":strings(&r.raw["tags"]).collect::<Vec<_>>(),
            "kind":if r.kind=="services"{"app"}else{"docker"},
            "state":state, "health":health, "detail":detail, "diagnostic":diagnostic, "ports":ports, "links":links,
            "dependencies":deps, "scope":r.scope, "control":if r.remote{"api"}else{&r.method},
            "ssh":ssh && !publishing,
            "connection":if r.remote{Value::Null}else{r.control["connection"].clone()},
            "readonly":preview || (r.readonly && !permissions.iter().any(|a|*a!="logs")), "allowed":permissions, "actions":tasks
        })
    }
    fn prepare(&self, r: &'a Resource, dependency: bool) -> Result<Runtime<'a>> {
        if dependency && !r.readonly {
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
        if r.readonly {
            rt.wait("available")?
        }
        Ok(rt)
    }
    fn run(
        &self,
        action: &str,
        names: &[String],
        task: Option<&str>,
        log_offset: u16,
    ) -> Result<Value> {
        let ws = self.env.ws;
        let mut op = operation(action);
        if op == "action" {
            let r = ws.get(&names[0])?;
            let t = &r.control["actions"][task.context(Diagnostic::action_required())?];
            ensure!(task_allowed(r, t), Diagnostic::action_forbidden());
            if let Some(builtin) = t["operation"].as_str() {
                op = builtin
            } else {
                progress::emit(&r.name, "starting", Diagnostic::running_action());
                progress::check()?;
                let result = self.runtime(r)?.task(t);
                progress::check()?;
                match &result {
                    Ok(_) => progress::emit(&r.name, "done", Diagnostic::command_completed()),
                    Err(e) => progress::emit(&r.name, "failed", Diagnostic::from_error(e)),
                }
                return result.map(|output| json!({"output":output}));
            }
        }
        let roots: Vec<_> = if names.is_empty() {
            ws.resources
                .values()
                .filter(|r| {
                    r.method != "command"
                        && r.permits(op)
                        && (op == "stop" || r.raw["autostart"] != false)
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
        if op == "logs" {
            return self.runtime(ws.get(&roots[0])?)?.logs(log_offset);
        }
        let mut order = ws.order(&roots)?;
        if op == "stop" {
            order.retain(|n| roots.contains(n));
            for other in ws
                .resources
                .values()
                .filter(|r| !r.remote && !roots.contains(&r.name))
            {
                if other.dependencies.iter().any(|d| roots.contains(&d.name))
                    && self.runtime(other)?.status()?.0 == "running"
                {
                    bail!(Diagnostic::resource_in_use(&other.name))
                }
            }
        }
        let required = ws.required(&roots)?;
        for name in &order {
            progress::emit(name, "queued", Diagnostic::queued());
        }
        let mut lines = Report::default();
        let mut runners = BTreeMap::new();
        for name in &order {
            progress::check()?;
            progress::emit(name, "preparing", Diagnostic::checking_settings());
            let resource = ws.get(name)?;
            if resource.remote {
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
            match self.prepare(resource, !roots.contains(name)) {
                Ok(rt) => {
                    if rt.r.readonly {
                        progress::emit(name, "done", Diagnostic::resource_available());
                    }
                    runners.insert(name, rt);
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
        if matches!(op, "stop" | "restart") {
            for n in order.iter().rev().filter(|n| roots.contains(n)) {
                progress::check()?;
                progress::emit(n, "stopping", Diagnostic::stopping());
                runners[n]
                    .stop()
                    .inspect_err(|e| progress::emit(n, "failed", Diagnostic::from_error(e)))?;
                progress::emit(n, "stopped", Diagnostic::stopped());
                lines.record(n, Diagnostic::outcome_stopped());
            }
        }
        if op == "stop" {
            return Ok(lines.finish());
        }
        let mut launched = Vec::new();
        let mut unavailable = BTreeSet::new();
        let result = (|| -> Result<()> {
            for name in &order {
                progress::check()?;
                let Some(rt) = runners.get(name) else {
                    continue;
                };
                if rt.r.readonly {
                    continue;
                }
                let mut start = || -> Result<StartOutcome> {
                    if !rt.r.dependencies.is_empty() {
                        progress::emit(name, "waiting", Diagnostic::checking_dependencies());
                    }
                    for d in &rt.r.dependencies {
                        if ws.get(&d.name)?.remote {
                            if !d.optional && d.condition == "healthy" {
                                ensure!(
                                    self.env.peers.status(ws.get(&d.name)?)?.1 == "healthy",
                                    Diagnostic::dependency_unhealthy(&d.name)
                                )
                            }
                            continue;
                        }
                        let Some(dep) = runners
                            .get(&d.name)
                            .filter(|_| !unavailable.contains(&d.name))
                        else {
                            if d.optional {
                                continue;
                            }
                            bail!(Diagnostic::dependency_unavailable(&d.name))
                        };
                        let condition = if d.condition.is_empty() && !dep.r.readonly {
                            "started"
                        } else {
                            &d.condition
                        };
                        if let Err(e) = dep.wait(condition)
                            && !d.optional
                        {
                            return Err(e);
                        }
                    }
                    progress::check()?;
                    progress::emit(name, "starting", Diagnostic::starting());
                    if progress::active() && rt.r.permits("stop") && !rt.any_running()? {
                        launched.push(name);
                    }
                    progress::check()?;
                    rt.start()
                };
                match start() {
                    Ok(msg) => {
                        if rt.r.method == "command" {
                            progress::emit(name, "done", Diagnostic::command_completed());
                        } else {
                            progress::emit(name, "running", Diagnostic::started());
                        }
                        match msg {
                            StartOutcome::Started => {
                                lines.record(name, Diagnostic::outcome_started())
                            }
                            StartOutcome::AlreadyRunning => {
                                lines.record(name, Diagnostic::already_running())
                            }
                            StartOutcome::Output(text) => lines.raw(name, text),
                        }
                    }
                    Err(_) if !required.contains(name) => {
                        progress::emit(name, "failed", Diagnostic::optional_failed());
                        unavailable.insert(name.clone());
                        lines.record(name, Diagnostic::outcome_optional_failed());
                    }
                    Err(e) => {
                        progress::emit(name, "failed", Diagnostic::from_error(&e));
                        return Err(e);
                    }
                }
            }
            progress::check()
        })();
        if progress::cancelled() {
            let mut failures = Vec::new();
            progress::cleanup(|| {
                for name in launched.into_iter().rev() {
                    progress::emit(name, "stopping", Diagnostic::cancelling_startup());
                    let stop = runners[name].stop();
                    match stop {
                        Ok(_) => progress::emit(name, "cancelled", Diagnostic::startup_cancelled()),
                        Err(e) => {
                            progress::emit(name, "failed", Diagnostic::from_error(&e));
                            failures.push(name.clone());
                        }
                    }
                }
            });
            ensure!(
                failures.is_empty(),
                Diagnostic::cleanup_failed(failures.join(", "))
            );
            bail!(Diagnostic::startup_cancelled());
        }
        result?;
        Ok(lines.finish())
    }
}
