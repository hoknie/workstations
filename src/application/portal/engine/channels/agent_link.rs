use super::agent_endpoint::AgentEndpoint;
use crate::portal::agent_link::AgentLink;
use crate::portal::registry;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::task::JoinHandle;
use workspaces::text;

impl AgentLink {
    pub(in crate::portal::engine) fn start(record: &Value, entry: Value) -> Result<Self> {
        let url = text(&record["url"]).to_owned();
        let base = registry::endpoint(&url)?;
        let online = Arc::new(AtomicBool::new(false));
        let key = record["credential"]
            .as_str()
            .context("missing agent credential")?
            .to_owned();
        // Never transfer an existing grant to a replacement configuration.
        let endpoint = AgentEndpoint::new(base, key)?;
        let task = (entry["path"].is_string()
            && entry["path"] == record["path"]
            && entry["mode"] == record["mode"]
            && !entry["url"].is_string()
            && entry["reverse"] != true)
            .then(|| tokio::spawn(endpoint.run(entry, Some(online.clone()))));
        Ok(Self { url, online, task })
    }

    pub(in crate::portal::engine) fn public(&self) -> Value {
        let stopped = self.task.as_ref().is_none_or(JoinHandle::is_finished);
        json!({"url":self.url,"online":!stopped && self.online.load(Ordering::Acquire),"stopped":stopped})
    }
}
