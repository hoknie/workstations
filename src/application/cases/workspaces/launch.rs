use super::{permissions::visible, session::Session};
use anyhow::{Context, Result, ensure};
use infrastructure::{environment::expand, runtime::Runtime};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use workspaces::ControlMethod;
use workspaces::Diagnostic;
use workspaces::{Resource, fields, strings};

impl<'a> Session<'a> {
    pub(super) fn variables(&self, row: &'a Resource, task: Option<&str>) -> Result<Value> {
        let global = &self.env.doc["env"];

        let runtime = self.runtime(row)?;
        let sources = self.launch_sources(row);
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
        Ok(json!({"values":values}))
    }

    fn launch_sources(&self, r: &'a Resource) -> BTreeMap<&'a str, &'static str> {
        let global = &self.env.doc["env"];
        let control = &r.placement.control["env"];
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

    pub(super) fn launch_variables(
        &self,
        r: &'a Resource,
        rt: &Runtime<'_>,
    ) -> BTreeMap<String, Value> {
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

    pub(super) fn launch_settings(&self, r: &Resource, rt: &Runtime<'_>) -> Value {
        let control = &r.placement.control;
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
            let path = self.station.paths.root.join(path);
            let path = path.to_string_lossy();
            if rt.displayable("source_dir", &path) {
                launch["source_dir"] = json!({"value":path,"configured":true});
            }
        }
        if r.placement.method == ControlMethod::Local
            || r.placement.method == ControlMethod::Compose
        {
            launch["autostart"] = setting(&r.raw["autostart"], json!(true));
            launch["wait_healthy"] = setting(&control["wait_healthy"], json!(false));
        }
        if r.placement.method == ControlMethod::Local {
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
}
