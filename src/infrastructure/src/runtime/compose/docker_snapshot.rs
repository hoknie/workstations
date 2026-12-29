use super::Runtime;
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use workspaces::strings;

type Services = BTreeMap<String, BTreeMap<String, Vec<Value>>>;
type Lookup = Arc<OnceLock<Option<Services>>>;

// One cache per in-flight observation. Only overlapping readers can share it.
#[derive(Default)]
pub struct DockerSnapshot {
    endpoints: Mutex<BTreeMap<Vec<Option<String>>, Lookup>>,
}

impl DockerSnapshot {
    pub(super) fn rows(&self, rt: &Runtime<'_>) -> Option<Vec<Value>> {
        let control = &rt.r.placement.control;
        // Compose can infer the project from YAML, .env or the working directory.
        // Guessing it here could associate a resource with an unrelated project.
        let project = rt.expand(control["project"].as_str()?).ok()?;
        if project.is_empty()
            || !project
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b))
        {
            return None;
        }
        let key = Self::endpoint(rt);
        let lookup = self
            .endpoints
            .lock()
            .unwrap()
            .entry(key)
            .or_default()
            .clone();
        let projects = lookup.get_or_init(|| Self::load(rt).ok()).as_ref()?;
        let services = projects.get(&project);
        let mut rows = Vec::new();
        for name in strings(&control["services"]) {
            if let Some(containers) = services.and_then(|s| s.get(name)) {
                rows.extend_from_slice(containers);
            }
        }
        Some(rows)
    }

    pub fn endpoint(rt: &Runtime<'_>) -> Vec<Option<String>> {
        let mut key = vec![
            rt.env
                .ssh
                .as_ref()
                .map(|(host, port)| format!("{host}:{port}")),
        ];
        for k in [
            "DOCKER_HOST",
            "DOCKER_CONTEXT",
            "DOCKER_CONFIG",
            "DOCKER_TLS_VERIFY",
            "DOCKER_CERT_PATH",
            "DOCKER_TLS",
            "DOCKER_API_VERSION",
            "HOME",
            "PATH",
            "SSH_AUTH_SOCK",
        ] {
            key.push(rt.env.child.get(k).cloned());
        }
        key
    }

    fn load(rt: &Runtime<'_>) -> Result<Services> {
        // Do not collect container commands, unrelated labels, or environment variables.
        let format = r#"[{{json (.Label "com.docker.compose.project")}},{{json (.Label "com.docker.compose.service")}},{{json (.Label "com.docker.compose.oneoff")}},{{json .State}},{{json .HealthStatus}},{{json .Status}}]"#;
        let output = rt.execute(
            [
                "docker",
                "ps",
                "-a",
                "--filter",
                "label=com.docker.compose.project",
                "--format",
                format,
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            false,
        )?;
        Self::parse(&output)
    }

    fn parse(output: &str) -> Result<Services> {
        let mut projects = Services::new();
        for line in output.lines().filter(|l| !l.trim().is_empty()) {
            let [project, service, oneoff, state, health, status]: [String; 6] =
                serde_json::from_str(line)?;
            if oneoff.eq_ignore_ascii_case("true") || service.is_empty() || project.is_empty() {
                continue;
            }
            // docker ps does not expose .ExitCode. Only a confirmed zero exit
            // counts as successful completion of a one-shot service.
            let exit = status
                .strip_prefix("Exited (")
                .and_then(|s| s.split_once(')'))
                .and_then(|(s, _)| s.parse::<i32>().ok());
            ensure!(
                state != "exited" || exit.is_some(),
                "unsupported Docker exit status"
            );
            let row = json!({"Service":service,"State":state,"Health":health,"ExitCode":exit});
            projects
                .entry(project)
                .or_default()
                .entry(service)
                .or_default()
                .push(row);
        }
        Ok(projects)
    }
}

#[cfg(test)]
mod tests {
    use super::DockerSnapshot;
    #[test]
    fn groups_replicas_by_project_and_skips_one_offs() {
        let data = DockerSnapshot::parse(
            r#"
["a","php","False","running","healthy","Up"]
["b","php","False","exited","none","Exited (137) yesterday"]
["a","php","True","exited","none","Exited (1) yesterday"]
["a","php","False","running","starting","Up"]
["a","init","False","exited","none","Exited (0) yesterday"]
"#,
        )
        .unwrap();
        assert_eq!(data["a"]["php"].len(), 2);
        assert_eq!(data["a"]["php"][1]["Health"], "starting");
        assert_eq!(data["a"]["init"][0]["ExitCode"], 0);
        assert_eq!(data["b"]["php"][0]["ExitCode"], 137);
        assert!(DockerSnapshot::parse("invalid").is_err());
    }
}
