use super::RecordKind;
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
        store.insert(RecordKind::Meta, "version", &json!(1)).await?;
        ensure!(
            store.get(RecordKind::Meta, "version").await? == Some(json!(1)),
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
    pub async fn insert(&self, kind: impl AsRef<str>, id: &str, v: &Value) -> Result<bool> {
        let kind = kind.as_ref();
        Ok(sqlx::query("INSERT INTO portal_records(kind,id,data) VALUES($1,$2,$3) ON CONFLICT(kind,id) DO NOTHING").bind(kind).bind(id).bind(self.encode(kind,id,v)?).execute(&self.pool).await?.rows_affected()==1)
    }
    pub async fn put(&self, kind: impl AsRef<str>, id: &str, v: &Value) -> Result<()> {
        let kind = kind.as_ref();
        sqlx::query("INSERT INTO portal_records(kind,id,data) VALUES($1,$2,$3) ON CONFLICT(kind,id) DO UPDATE SET data=excluded.data").bind(kind).bind(id).bind(self.encode(kind,id,v)?).execute(&self.pool).await?;
        Ok(())
    }
    pub async fn get(&self, kind: impl AsRef<str>, id: &str) -> Result<Option<Value>> {
        let kind = kind.as_ref();
        let row: Option<String> =
            sqlx::query_scalar("SELECT data FROM portal_records WHERE kind=$1 AND id=$2")
                .bind(kind)
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        row.map(|v| self.decode(kind, id, &v)).transpose()
    }
    pub async fn take(&self, kind: impl AsRef<str>, id: &str) -> Result<Option<Value>> {
        let kind = kind.as_ref();
        let row: Option<String> =
            sqlx::query_scalar("DELETE FROM portal_records WHERE kind=$1 AND id=$2 RETURNING data")
                .bind(kind)
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        row.map(|v| self.decode(kind, id, &v)).transpose()
    }
    pub async fn remove(&self, kind: impl AsRef<str>, id: &str) -> Result<()> {
        let kind = kind.as_ref();
        sqlx::query("DELETE FROM portal_records WHERE kind=$1 AND id=$2")
            .bind(kind)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub async fn list(&self, kind: impl AsRef<str>) -> Result<Vec<Value>> {
        let kind = kind.as_ref();
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT id,data FROM portal_records WHERE kind=$1 ORDER BY id")
                .bind(kind)
                .fetch_all(&self.pool)
                .await?;
        rows.into_iter()
            .map(|(id, v)| self.decode(kind, &id, &v))
            .collect()
    }
    pub async fn mark_notification_read(
        &self,
        id: &str,
        visible: impl Fn(&Value) -> bool,
    ) -> Result<Option<Value>> {
        let kind = RecordKind::Notifications.as_ref();
        let Some(data): Option<String> =
            sqlx::query_scalar("SELECT data FROM portal_records WHERE kind=$1 AND id=$2")
                .bind(kind)
                .bind(id)
                .fetch_optional(&self.pool)
                .await?
        else {
            return Ok(None);
        };
        let mut row = self.decode(kind, id, &data)?;
        if !visible(&row) {
            return Ok(None);
        }
        row["read"] = json!(true);
        // A stale click must never recreate a cleared notification or replace a newer one.
        let result =
            sqlx::query("UPDATE portal_records SET data=$1 WHERE kind=$2 AND id=$3 AND data=$4")
                .bind(self.encode(kind, id, &row)?)
                .bind(kind)
                .bind(id)
                .bind(data)
                .execute(&self.pool)
                .await?;
        Ok((result.rows_affected() == 1).then_some(row))
    }
    pub async fn mark_notifications_read(&self, visible: impl Fn(&Value) -> bool) -> Result<u64> {
        let kind = RecordKind::Notifications.as_ref();
        let mut tx = self.pool.begin().await?;
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT id,data FROM portal_records WHERE kind=$1 ORDER BY id")
                .bind(kind)
                .fetch_all(&mut *tx)
                .await?;
        let mut updated = 0;
        for (id, data) in rows {
            let mut row = self.decode(kind, &id, &data)?;
            if row["read"] == true || !visible(&row) {
                continue;
            }
            row["read"] = json!(true);
            // A new health event can replace the same ID during a bulk update.
            updated += sqlx::query(
                "UPDATE portal_records SET data=$1 WHERE kind=$2 AND id=$3 AND data=$4",
            )
            .bind(self.encode(kind, &id, &row)?)
            .bind(kind)
            .bind(id)
            .bind(data)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        }
        tx.commit().await?;
        Ok(updated)
    }
    pub async fn clear_notifications(&self, visible: impl Fn(&Value) -> bool) -> Result<u64> {
        let kind = RecordKind::Notifications.as_ref();
        let mut tx = self.pool.begin().await?;
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT id,data FROM portal_records WHERE kind=$1 ORDER BY id")
                .bind(kind)
                .fetch_all(&mut *tx)
                .await?;
        let mut removed = 0;
        for (id, data) in rows {
            if visible(&self.decode(kind, &id, &data)?) {
                // Preserve a concurrent health update which reuses the notification ID.
                removed +=
                    sqlx::query("DELETE FROM portal_records WHERE kind=$1 AND id=$2 AND data=$3")
                        .bind(kind)
                        .bind(id)
                        .bind(data)
                        .execute(&mut *tx)
                        .await?
                        .rows_affected();
            }
        }
        tx.commit().await?;
        Ok(removed)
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
            rows.iter()
                .any(|(k, i, _)| k == RecordKind::Meta.as_ref() && i == "version"),
            "missing schema version"
        );
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM portal_records")
            .execute(&mut *tx)
            .await?;
        for (k, i, data) in rows {
            let decoded = self.decode(&k, &i, &data)?;
            if k == RecordKind::Meta.as_ref() && i == "version" {
                ensure!(decoded == 1, "unsupported schema version")
            }
            if k.parse::<RecordKind>().is_ok_and(RecordKind::transient) {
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
