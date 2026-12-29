use super::super::{
    RemoteCollection, backup, engine, history, operations, organizations, registry,
};

use crate::portal::Caller;
use crate::portal::PortalError;
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;

use crate::portal::types::config_request::ConfigRequest;
use anyhow::{Context, Result, ensure};
use axum::http::Method;
use infrastructure::portal::RecordKind;
use portal_domain::{Availability, HistoryKind};
use serde_json::{Value, json};
use workspaces::Operation as Op;
use workspaces::text;

impl Caller<'_> {
    pub(super) async fn request(self, method: Method, path: &[&str], q: &Value) -> Result<Value> {
        let p = self.portal;
        let a = self.actor;

        match (method.clone(), path) {
            (Method::GET, ["me"]) => {
                let cfg = p.effective().await?;
                let mut intervals =
                    json!({"active":2,"background":15,"heartbeat":10,"offline":30,"reconnect":60});
                if cfg["intervals"].is_object() {
                    workspaces::merge(&mut intervals, cfg["intervals"].clone())
                }
                Ok(
                    json!({"id":a.id,"name":a.name,"admin":a.admin,"audit":a.allowed("","","",authorization::Action::Audit),"team":p.configuration.team,"organization":cfg["organization"],"intervals":intervals,"cache_ttl":cfg["cache_ttl"].as_u64().unwrap_or(0),"workspace_edit":cfg["workspace_edit"]==true}),
                )
            }
            (Method::GET, ["workspaces"]) => {
                let mut rows = registry::entries(p)
                    .await?
                    .iter()
                    .filter(|w| a.visible(text(&w["id"])))
                    .map(registry::public)
                    .collect::<Vec<_>>();
                engine::managed::annotate(p, &mut rows).await;
                organizations::merge(p, &mut rows, RemoteCollection::Workspaces).await;
                let mut counts = std::collections::HashMap::new();
                for row in &rows {
                    *counts.entry(text(&row["name"]).to_owned()).or_insert(0) += 1;
                }
                for row in &mut rows {
                    if counts[text(&row["name"])] > 1 {
                        row["description"] = json!(
                            format!("{} [{}]", text(&row["description"]), text(&row["id"])).trim()
                        );
                    }
                }
                Ok(json!(rows))
            }
            (Method::POST, ["workspaces"]) => p.save_workspace(a, q, false).await,
            (Method::DELETE, ["workspaces", id]) => registry::remove(p, a, id).await,
            (Method::POST, ["workspaces", id, "agent"]) => p.connect_agent(a, id, q).await,
            (Method::DELETE, ["workspaces", id, "agent"]) => {
                engine::managed::disconnect(p, a, id).await
            }
            (Method::GET, ["workspaces", id, "layout"]) => {
                if id.contains('~') {
                    return self
                        .proxy(id, RemoteCollection::Workspaces, "/layout", None)
                        .await;
                }
                let e = registry::entry(p, a, id).await?;
                p.execute_workspace(a, &e, &json!({"action":Op::Layout}))
                    .await
                    .context(PortalError::WorkspaceUnavailable)
            }
            (Method::GET, ["workspaces", id]) if id.contains('~') => {
                self.proxy(id, RemoteCollection::Workspaces, "", None).await
            }
            (Method::GET, ["workspaces", id]) => {
                p.workspace_status(a, id, engine::Mode::Execute(None)).await
            }
            (Method::POST, ["workspaces", id, kind @ ("query" | "operations")])
                if id.contains('~') =>
            {
                self.proxy(
                    id,
                    RemoteCollection::Workspaces,
                    &format!("/{kind}"),
                    Some(q),
                )
                .await
            }
            (Method::POST, ["workspaces", id, "query"]) => {
                ensure!(
                    matches!(
                        text(&q["action"]).parse::<Op>(),
                        Ok(Op::Logs | Op::Placement | Op::Status | Op::Runtime | Op::Variables)
                    ),
                    PortalError::Denied
                );
                let e = registry::entry(p, a, id).await?;
                p.execute_workspace(a, &e, q).await
            }
            (Method::POST, ["workspaces", id, "operations"]) => {
                operations::submit(self, id, q).await
            }
            (Method::POST, ["operations", "bulk"]) => operations::bulk(self, q).await,
            (Method::POST, ["operations", id, action]) => {
                let action = action
                    .parse::<portal_domain::ReviewAction>()
                    .map_err(|_| anyhow::anyhow!(PortalError::NotFound))?;
                if id.contains('~') {
                    self.proxy(
                        id,
                        RemoteCollection::Operations,
                        &format!("/{action}"),
                        Some(q),
                    )
                    .await
                } else {
                    p.review_operation(a, id, action, text(&q["reason"])).await
                }
            }
            (Method::GET, [kind @ ("operations" | "audit" | "notifications")]) => {
                let kind = kind
                    .parse::<HistoryKind>()
                    .map_err(|_| anyhow::anyhow!(PortalError::NotFound))?;
                let mut rows = history::list(p, a, kind).await?;
                let remote = match kind {
                    HistoryKind::Operations => RemoteCollection::Operations,
                    HistoryKind::Audit => RemoteCollection::Audit,
                    HistoryKind::Notifications => return Ok(rows),
                };
                organizations::merge(p, rows.as_array_mut().unwrap(), remote).await;
                Ok(rows)
            }
            (Method::GET, ["notifications", "page", filter, offset]) => {
                let filter = filter.parse().map_err(|_| PortalError::NotFound)?;
                let offset = offset.parse().map_err(|_| PortalError::NotFound)?;
                p.notification_page(a, filter, offset).await
            }
            (Method::DELETE, ["notifications"]) => history::clear_notifications(p, a).await,
            (Method::POST, ["notifications", "read-all"]) => history::mark_all(p, a).await,
            (Method::POST, ["notifications", id]) => history::mark(p, a, id).await,
            (Method::GET, ["preferences"]) => Ok(p
                .db
                .get(RecordKind::Preferences, &a.id)
                .await?
                .unwrap_or(json!({}))),
            (Method::PUT, ["preferences"]) => {
                p.db.put(RecordKind::Preferences, &a.id, q).await?;
                Ok(q.clone())
            }
            (Method::GET, ["organizations"]) => organizations::list(p).await,
            (Method::POST, ["organizations"]) => organizations::save(p, q).await,
            (Method::DELETE, ["organizations", id]) => {
                organizations::session(p, id, None).await?;
                p.db.remove(RecordKind::Organization, id).await?;
                Ok(json!({}))
            }
            (Method::POST, ["organizations", id, "session"]) => {
                organizations::session(p, id, Some(text(&q["code"]))).await
            }
            (Method::DELETE, ["organizations", id, "session"]) => {
                organizations::session(p, id, None).await
            }
            (Method::GET, ["config"]) => p.configure(a, None, ConfigRequest::Read).await,
            (Method::GET, ["config", "history"]) => {
                p.configure(a, None, ConfigRequest::History).await
            }
            (Method::POST, ["config"]) => p.configure(a, None, ConfigRequest::Edit(q)).await,
            (Method::GET, ["workspaces", id, "config"]) => {
                p.configure(a, Some(id), ConfigRequest::Read).await
            }
            (Method::GET, ["workspaces", id, "config", "history"]) => {
                p.configure(a, Some(id), ConfigRequest::History).await
            }
            (Method::POST, ["workspaces", id, "config"]) => {
                p.configure(a, Some(id), ConfigRequest::Edit(q)).await
            }
            (Method::GET | Method::POST, ["backups"]) => {
                ensure!(
                    a.admin && a.allowed("", "", "", authorization::Action::Backup),
                    PortalError::Denied
                );
                if method == Method::GET {
                    return Ok(json!(backup::list(p).await?));
                }
                ensure!(a.recent(), PortalError::SignInAgain);
                p.audit(a, AuditEvent::Backup, "portal", AuditOutcome::Requested)
                    .await?;
                let meta = backup::create(p).await?;
                p.audit(a, AuditEvent::Backup, "portal", AuditOutcome::Succeeded)
                    .await?;
                Ok(meta)
            }
            (Method::GET, ["about"]) if a.admin => {
                Ok(json!({"version": env!("CARGO_PKG_VERSION")}))
            }
            (Method::GET, ["about", "latest"]) if a.admin => {
                Ok(json!(super::super::releases::latest().await.ok()))
            }
            (Method::GET, ["system"]) if a.admin => {
                super::super::system_metric::SystemMetric::snapshot(p).await
            }
            _ => anyhow::bail!(PortalError::NotFound),
        }
    }
}

impl crate::portal::Portal {
    pub(super) async fn workspace_status(
        &self,
        a: &crate::portal::Actor,
        id: &str,
        mode: engine::Mode,
    ) -> Result<Value> {
        let p = self;
        let e = registry::entry(p, a, id).await?;
        let mut result = p
            .dispatch_workspace(a, &e, &json!({"action":Op::Status}), mode)
            .await;
        if let Ok(snapshot) = &mut result {
            p.scheduler.lock().await.startup.project(id, snapshot);
        }
        let state = match &result {
            Ok(v)
                if workspaces::items(&v["services"])
                    .any(|s| s["health"] == workspaces::Health::Unhealthy.as_ref()) =>
            {
                Availability::Unhealthy
            }
            Ok(v) if workspaces::items(&v["services"]).any(|s| s["health_pending"] == true) => {
                return result;
            }
            Ok(_) => Availability::Online,
            Err(_) => Availability::Offline,
        };
        p.observe_workspace(a, id, state).await?;
        result.context(PortalError::WorkspaceUnavailable)
    }
}
