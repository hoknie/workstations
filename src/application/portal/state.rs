use super::{Actor, now};
use crate::portal::types::startup::PortalStartup;
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use infrastructure::portal::{Store, private_dir, private_write};
use serde_json::{Value, json};
use std::{fs, sync::Arc};
use tokio::sync::{Mutex, broadcast};
use uuid::Uuid;

#[derive(Clone)]
pub(crate) struct Portal {
    pub configuration: super::settings::PortalSettings,
    pub lifecycle: super::lifecycle::Lifecycle,
    pub scheduler: Arc<Mutex<super::scheduler::OperationScheduler>>,
    pub db: Store,
    pub agents: Arc<Mutex<std::collections::HashMap<String, super::agent_link::AgentLink>>>,
    pub client: reqwest::Client,
}
impl Portal {
    pub async fn new(
        PortalStartup {
            home,
            path,
            cfg,
            team,
        }: PortalStartup,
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
            db,
            client,
            scheduler: Default::default(),
            agents: Default::default(),
            configuration: super::settings::PortalSettings {
                home,
                path,
                had_file,
                cfg,
                team,
                origin,

                token: if team {
                    String::new()
                } else {
                    format!("{}{}", Uuid::new_v4(), Uuid::new_v4())
                },
            },
            lifecycle: super::lifecycle::Lifecycle {
                progress: Default::default(),
                started: now(),
                events: broadcast::channel(64).0,
                edit: Default::default(),
                shutdown: Default::default(),
            },
        })
    }
    pub async fn settings(&self) -> Result<Value> {
        let portal = self.clone();
        infrastructure::portal::blocking(move || portal.load_settings()).await
    }
    fn load_settings(&self) -> Result<Value> {
        let mut settings = if self.configuration.had_file || self.configuration.path.is_file() {
            ensure!(
                self.configuration.path.is_file(),
                "portal configuration removed"
            );
            ::config::load_portal(&self.configuration.path)?
        } else {
            self.configuration.cfg.clone()
        };
        let file = self.configuration.home.join("oidc.json");
        if self.configuration.team && settings["oidc"].is_null() && file.is_file() {
            settings["oidc"] =
                serde_json::from_slice(&self.db.decrypt("oidc", &fs::read_to_string(file)?)?)?;
        }
        Ok(settings)
    }
    pub async fn effective(&self) -> Result<Value> {
        let mut cfg = self.settings().await?;
        if let Some(v) = self.db.get(RecordKind::Settings, "overlay").await? {
            for k in super::records::configuration::EDITABLE_FIELDS {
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
    pub async fn secret(&self, reference: &str) -> Result<String> {
        let portal = self.clone();
        let reference = reference.to_owned();
        infrastructure::portal::blocking(move || portal.read_secret(&reference)).await
    }
    fn read_secret(&self, reference: &str) -> Result<String> {
        if let Some(id) = reference.strip_prefix("secret:") {
            let key = Uuid::parse_str(id)?.to_string();
            return Ok(String::from_utf8(self.db.decrypt(
                &key,
                &fs::read_to_string(self.configuration.home.join("secrets").join(&key))?,
            )?)?);
        }
        Self::external(reference)
    }
    pub async fn save_secret(&self, secret: &str) -> Result<String> {
        let portal = self.clone();
        let secret = secret.to_owned();
        infrastructure::portal::blocking(move || portal.write_secret(&secret)).await
    }
    fn write_secret(&self, secret: &str) -> Result<String> {
        let id = Uuid::new_v4().to_string();
        let dir = self.configuration.home.join("secrets");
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
        self.record_audit(&actor.id, action, target, outcome).await
    }
    pub async fn record_audit(
        &self,
        actor: &str,
        action: impl AsRef<str>,
        target: &str,
        outcome: impl AsRef<str>,
    ) -> Result<()> {
        let id = Uuid::new_v4().to_string();
        self.db.put(RecordKind::Audit,&id,&json!({"id":id,"actor":actor,"action":action.as_ref(),"target":target,"outcome":outcome.as_ref(),"created":now()})).await?;
        let _ = self.lifecycle.events.send(());
        Ok(())
    }
}
