use super::{Actor, now};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use infrastructure::portal::{Store, private_dir, private_write};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::Arc};
use tokio::sync::{Mutex, broadcast};
use uuid::Uuid;

#[derive(Clone)]
pub(crate) struct Portal {
    pub team: bool,
    pub home: PathBuf,
    pub path: PathBuf,
    pub cfg: Value,
    pub token: String,
    pub origin: String,
    pub db: Store,
    pub started: i64,
    pub events: broadcast::Sender<()>,
    pub agents: Arc<Mutex<std::collections::HashMap<String, super::engine::agent_link::AgentLink>>>,
    pub edit: Arc<Mutex<()>>,
    pub admission: Arc<Mutex<()>>,
    pub shutdown: Arc<tokio::sync::Notify>,
    pub client: reqwest::Client,
    pub had_file: bool,
}
impl Portal {
    pub async fn new(
        home: PathBuf,
        path: PathBuf,
        cfg: Value,
        team: bool,
        origin: String,
    ) -> Result<Self> {
        private_dir(&home)?;
        let target = cfg["database"].as_str().map(Self::external).transpose()?;
        let db = Store::open(&home, target.as_deref()).await?;
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        let had_file = path.is_file();
        Ok(Self {
            home,
            path,
            had_file,
            cfg,
            team,
            origin,
            db,
            client,
            started: now(),
            token: if team {
                String::new()
            } else {
                format!("{}{}", Uuid::new_v4(), Uuid::new_v4())
            },
            events: broadcast::channel(64).0,
            agents: Default::default(),
            edit: Default::default(),
            admission: Default::default(),
            shutdown: Default::default(),
        })
    }
    pub fn settings(&self) -> Result<Value> {
        let mut settings = if self.had_file || self.path.is_file() {
            ensure!(self.path.is_file(), "portal configuration removed");
            ::config::load_portal(&self.path)?
        } else {
            self.cfg.clone()
        };
        let file = self.home.join("oidc.json");
        if self.team && settings["oidc"].is_null() && file.is_file() {
            settings["oidc"] =
                serde_json::from_slice(&self.db.decrypt("oidc", &fs::read_to_string(file)?)?)?;
        }
        Ok(settings)
    }
    pub async fn effective(&self) -> Result<Value> {
        let mut cfg = self.settings()?;
        if let Some(v) = self.db.get(RecordKind::Settings, "overlay").await? {
            for k in ["organization", "intervals", "notifications"] {
                if !v[k].is_null() {
                    cfg[k] = v[k].clone();
                }
            }
        }
        Ok(cfg)
    }
    pub fn external(reference: &str) -> Result<String> {
        if let Some(k) = reference.strip_prefix("env:") {
            return std::env::var(k).context("missing secret environment variable");
        }
        if let Some(path) = reference.strip_prefix("file:") {
            return Ok(fs::read_to_string(path)?.trim_end().to_string());
        }
        anyhow::bail!("expected env:NAME or file:PATH")
    }
    pub fn secret(&self, reference: &str) -> Result<String> {
        if let Some(id) = reference.strip_prefix("secret:") {
            let key = Uuid::parse_str(id)?.to_string();
            return Ok(String::from_utf8(self.db.decrypt(
                &key,
                &fs::read_to_string(self.home.join("secrets").join(&key))?,
            )?)?);
        }
        Self::external(reference)
    }
    pub fn save_secret(&self, secret: &str) -> Result<String> {
        let id = Uuid::new_v4().to_string();
        let dir = self.home.join("secrets");
        private_dir(&dir)?;
        private_write(
            &dir.join(&id),
            self.db.encrypt(&id, secret.as_bytes())?.as_bytes(),
        )?;
        Ok(format!("secret:{id}"))
    }
    pub async fn audit(
        &self,
        actor: &Actor,
        action: impl AsRef<str>,
        target: &str,
        outcome: impl AsRef<str>,
    ) -> Result<()> {
        let id = Uuid::new_v4().to_string();
        self.db.put(RecordKind::Audit,&id,&json!({"id":id,"actor":actor.id,"action":action.as_ref(),"target":target,"outcome":outcome.as_ref(),"created":now()})).await?;
        let _ = self.events.send(());
        Ok(())
    }
}
