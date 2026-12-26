use super::{cipher::Cipher, vault};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use sqlx::{AnyPool, any::AnyPoolOptions};
use std::{
    path::Path,
    sync::{Arc, Once},
};

#[derive(Clone)]
pub struct Store {
    pool: AnyPool,
    cipher: Arc<Cipher>,
    pub postgres: bool,
}
impl Store {
    pub async fn open(home: &Path, url: Option<&str>) -> Result<Self> {
        static INIT: Once = Once::new();
        INIT.call_once(sqlx::any::install_default_drivers);
        let cipher = Arc::new(vault::key(home)?);
        let postgres = url.is_some();
        let target = if let Some(s) = url {
            ensure!(
                s.starts_with("postgres://") || s.starts_with("postgresql://"),
                "expected a PostgreSQL URL"
            );
            s.to_string()
        } else {
            format!("sqlite://{}?mode=rwc", home.join("portal.db").display())
        };
        let pool = AnyPoolOptions::new()
            .max_connections(if postgres { 8 } else { 1 })
            .connect(&target)
            .await?;
        sqlx::query(include_str!("migrations/001.sql"))
            .execute(&pool)
            .await?;
        let store = Self {
            pool,
            cipher,
            postgres,
        };
        store.insert("meta", "version", &json!(1)).await?;
        ensure!(
            store.get("meta", "version").await? == Some(json!(1)),
            "unsupported database version"
        );
        Ok(store)
    }
    pub fn encrypt(&self, label: &str, data: &[u8]) -> Result<String> {
        self.cipher.seal(label, data)
    }
    pub fn decrypt(&self, label: &str, data: &str) -> Result<Vec<u8>> {
        self.cipher.open(label, data)
    }
    fn encode(&self, kind: &str, id: &str, v: &Value) -> Result<String> {
        self.encrypt(&format!("{kind}/{id}"), &serde_json::to_vec(v)?)
    }
    fn decode(&self, kind: &str, id: &str, v: &str) -> Result<Value> {
        Ok(serde_json::from_slice(
            &self.decrypt(&format!("{kind}/{id}"), v)?,
        )?)
    }
    pub async fn insert(&self, kind: &str, id: &str, v: &Value) -> Result<bool> {
        Ok(sqlx::query("INSERT INTO portal_records(kind,id,data) VALUES($1,$2,$3) ON CONFLICT(kind,id) DO NOTHING").bind(kind).bind(id).bind(self.encode(kind,id,v)?).execute(&self.pool).await?.rows_affected()==1)
    }
    pub async fn put(&self, kind: &str, id: &str, v: &Value) -> Result<()> {
        sqlx::query("INSERT INTO portal_records(kind,id,data) VALUES($1,$2,$3) ON CONFLICT(kind,id) DO UPDATE SET data=excluded.data").bind(kind).bind(id).bind(self.encode(kind,id,v)?).execute(&self.pool).await?;
        Ok(())
    }
    pub async fn get(&self, kind: &str, id: &str) -> Result<Option<Value>> {
        let row: Option<String> =
            sqlx::query_scalar("SELECT data FROM portal_records WHERE kind=$1 AND id=$2")
                .bind(kind)
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        row.map(|v| self.decode(kind, id, &v)).transpose()
    }
    pub async fn take(&self, kind: &str, id: &str) -> Result<Option<Value>> {
        let row: Option<String> =
            sqlx::query_scalar("DELETE FROM portal_records WHERE kind=$1 AND id=$2 RETURNING data")
                .bind(kind)
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        row.map(|v| self.decode(kind, id, &v)).transpose()
    }
    pub async fn remove(&self, kind: &str, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM portal_records WHERE kind=$1 AND id=$2")
            .bind(kind)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub async fn list(&self, kind: &str) -> Result<Vec<Value>> {
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT id,data FROM portal_records WHERE kind=$1 ORDER BY id")
                .bind(kind)
                .fetch_all(&self.pool)
                .await?;
        rows.into_iter()
            .map(|(id, v)| self.decode(kind, &id, &v))
            .collect()
    }
    pub async fn snapshot(&self) -> Result<Vec<u8>> {
        let rows: Vec<(String, String, String)> =
            sqlx::query_as("SELECT kind,id,data FROM portal_records ORDER BY kind,id")
                .fetch_all(&self.pool)
                .await?;
        Ok(self
            .encrypt("portal-backup-v1", &serde_json::to_vec(&rows)?)?
            .into_bytes())
    }
    pub async fn restore(&self, bytes: &[u8]) -> Result<()> {
        let rows: Vec<(String, String, String)> = serde_json::from_slice(
            &self.decrypt("portal-backup-v1", std::str::from_utf8(bytes)?)?,
        )?;
        ensure!(
            rows.iter().any(|(k, i, _)| k == "meta" && i == "version"),
            "missing schema version"
        );
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM portal_records")
            .execute(&mut *tx)
            .await?;
        for (k, i, data) in rows {
            let decoded = self.decode(&k, &i, &data)?;
            if k == "meta" && i == "version" {
                ensure!(decoded == 1, "unsupported schema version")
            }
            if matches!(
                k.as_str(),
                "session"
                    | "sessions"
                    | "pair"
                    | "bootstrap"
                    | "org_session"
                    | "org_catalog"
                    | "oidc_state"
            ) {
                continue;
            }
            sqlx::query("INSERT INTO portal_records(kind,id,data) VALUES($1,$2,$3)")
                .bind(k)
                .bind(i)
                .bind(data)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
