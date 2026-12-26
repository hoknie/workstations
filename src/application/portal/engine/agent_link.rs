use super::agent;
use crate::portal::registry;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::task::JoinHandle;
use workspaces::text;

pub(crate) struct AgentLink {
    url: String,
    online: Arc<AtomicBool>,
    pub(super) task: Option<JoinHandle<Result<()>>>,
}

impl Drop for AgentLink {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

impl AgentLink {
    pub(super) fn start(record: &Value, entry: Value) -> Result<Self> {
        let url = text(&record["url"]).to_owned();
        let base = registry::endpoint(&url)?;
        let online = Arc::new(AtomicBool::new(false));
        let key = record["credential"]
            .as_str()
            .context("missing agent credential")?
            .to_owned();
        // Never transfer an existing grant to a replacement configuration.
        let task = (entry["path"].is_string()
            && entry["path"] == record["path"]
            && entry["mode"] == record["mode"]
            && !entry["url"].is_string()
            && entry["reverse"] != true)
            .then(|| tokio::spawn(agent::run(base, entry, key, Some(online.clone()))));
        Ok(Self { url, online, task })
    }

    pub(super) fn public(&self) -> Value {
        let stopped = self.task.as_ref().is_none_or(JoinHandle::is_finished);
        json!({"url":self.url,"online":!stopped && self.online.load(Ordering::Acquire),"stopped":stopped})
    }
}
