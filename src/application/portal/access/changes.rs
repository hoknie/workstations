use super::{
    Actor, AdminAction, AdminKind,
    admin::scrub,
    credentials::{duration, hash, random},
    directory::{configured, key},
    policies::directory_view::DirectoryView,
};
use crate::portal::{Portal, PortalError, now};
use anyhow::{Context, Result, ensure};
use authorization::{BuiltinRole, valid_grants};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use uuid::Uuid;
impl Portal {
    pub(super) async fn change_access(
        &self,
        actor: &Actor,
        kind: AdminKind,
        action: AdminAction,
        value: &Value,
    ) -> Result<Value> {
        ensure!(actor.recent(), PortalError::SignInAgain);
        let _guard = self.lifecycle.edit.lock().await;
        // Re-resolve after waiting for another administrator's edit to finish.
        let checked;
        let actor = if let Some(session) = &actor.authentication.session {
            checked = super::session::current(self, session).await?;
            ensure!(
                kind.permitted(&checked) && checked.recent(),
                "access denied"
            );
            &checked
        } else {
            ensure!(actor.authentication.local, "session required");
            actor
        };
        let cfg = self.settings().await?;
        let id = if matches!(kind, AdminKind::Tokens | AdminKind::Invitations)
            && action == AdminAction::Save
        {
            Uuid::new_v4().to_string()
        } else {
            key(value)?.to_owned()
        };
        ensure!(
            configured(&cfg, kind, &id).is_none()
                && (kind != AdminKind::Roles || id.parse::<BuiltinRole>().is_err()),
            "managed by configuration"
        );
        let previous = self.db.get(kind, &id).await?;
        if !actor.owner {
            for entry in previous.iter().chain([value]) {
                super::delegation::authorize(
                    DirectoryView {
                        portal: self,
                        settings: &cfg,
                    },
                    actor,
                    entry,
                )
                .await?;
            }
        }
        if action == AdminAction::Remove {
            if kind == AdminKind::Users {
                // Keep a tombstone so auto-join cannot re-admit an explicitly removed subject.
                self.db
                    .put(
                        RecordKind::RemovedUsers,
                        &id,
                        &json!({"issuer":cfg["oidc"]["issuer"]}),
                    )
                    .await?;
            }
            self.db.remove(kind, &id).await?;
            if kind == AdminKind::Users {
                super::session::revoke_for_user(self, &id).await?;
            } else if matches!(kind, AdminKind::Sessions | AdminKind::Tokens) {
                for s in self.db.list(RecordKind::Sessions).await? {
                    if kind == AdminKind::Sessions && s["parent"] == id {
                        self.db.remove(RecordKind::Sessions, key(&s)?).await?;
                    }
                }
                self.db.remove(RecordKind::Touch, &id).await?;
            }
            return Ok(json!({}));
        }
        ensure!(
            kind != AdminKind::Sessions
                && (action == AdminAction::Save
                    || (kind == AdminKind::Tokens && action == AdminAction::Rotate)),
            "unknown action"
        );
        let mut item = if action == AdminAction::Rotate {
            previous.context("unknown token")?
        } else {
            scrub(value)?
        };
        item["id"] = json!(id);
        let mut result = json!({"id":id});
        match kind {
            AdminKind::Roles => ensure!(valid_grants(&item["grants"]), "missing grants"),
            AdminKind::Users => item["issuer"] = cfg["oidc"]["issuer"].clone(),
            AdminKind::Invitations => {
                ensure!(
                    value["email"].as_str().is_some_and(|s| s.contains('@')),
                    "invalid email"
                );
                let secret = random();
                item["digest"] = json!(hash(&secret));
                item["issuer"] = cfg["oidc"]["issuer"].clone();
                item["email"] = value["email"].clone();
                item["expires"] = json!(now() + duration(&cfg, "invitation", 604800));
                result["link"] = json!(format!("{}/#invite={secret}", self.configuration.origin));
            }
            AdminKind::Tokens => {
                if action == AdminAction::Save {
                    let account = value["account"].as_str().unwrap_or(&id);
                    ensure!(
                        !account.is_empty()
                            && account.len() <= 128
                            && account
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)),
                        "invalid account"
                    );
                    ensure!(
                        account == id || actor.owner,
                        "owner required for named accounts"
                    );
                    item["account"] = json!(account);
                }
                let secret = random();
                item["digest"] = json!(hash(&secret));
                item["service"] = json!(true);
                let expiry = value["expires"].as_i64().unwrap_or(now() + 30 * 86400);
                ensure!(
                    expiry > now() && expiry <= now() + 365 * 86400,
                    "invalid expiration"
                );
                item["expires"] = json!(expiry);
                result["secret"] = json!(format!("svc.{id}.{secret}"));
            }
            _ => {}
        }
        self.db.put(kind, &id, &item).await?;
        if kind == AdminKind::Users {
            self.db.remove(RecordKind::RemovedUsers, &id).await?;
            if item["disabled"] == true {
                super::session::revoke_for_user(self, &id).await?;
            }
        }
        if self.configuration.team && AdminKind::Tokens.permitted(actor) {
            result["enrollments"] = crate::portal::enrollments::pending(self).await?;
        }
        Ok(result)
    }
}
