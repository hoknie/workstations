use super::directory_view::DirectoryView;
use crate::portal::{access::credentials::duration, now};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
impl DirectoryView<'_> {
    pub(in crate::portal::access) async fn touch(self, id: &str, active: bool) -> Result<Value> {
        let s = self
            .portal
            .db
            .get(RecordKind::Sessions, id)
            .await?
            .context("unknown session")?;
        let created = s["created"].as_i64().unwrap_or_default();
        let last = self
            .portal
            .db
            .get(RecordKind::Touch, id)
            .await?
            .as_ref()
            .and_then(|v| v["last_used"].as_i64())
            .unwrap_or(created);
        let time = now();
        ensure!(
            s["issuer"].is_string()
                && s["issuer"] == self.settings["oidc"]["issuer"]
                && s["client_id"] == self.settings["oidc"]["client_id"]
                && s["expires"].as_i64().unwrap_or_default() > time
                && created + duration(self.settings, "lifetime", 86400) > time
                && last + duration(self.settings, "idle", 7200) > time,
            "invalid or expired session"
        );
        // Touch separately so concurrent logout can never be undone by a stale request.
        if active && time > last {
            self.portal
                .db
                .put(RecordKind::Touch, id, &json!({"id":id,"last_used":time}))
                .await?;
        }
        Ok(s)
    }
}
