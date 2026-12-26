use super::RemoteCollection;
use super::{
    Actor, Portal, access, backup, config, engine, history, operations, organizations, registry,
};
use crate::portal::PortalError;
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use infrastructure::portal::RecordKind;
use portal_domain::{Availability, HistoryKind};
use serde_json::{Value, json};
use workspaces::Operation as Op;
use workspaces::text;

pub(super) fn bearer(h: &HeaderMap) -> &str {
    h.get("authorization")
        .and_then(|s| s.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or_default()
}
pub(super) fn reauthenticate() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({"code":"reauth_required","error":"Sign in again to continue."})),
    )
        .into_response()
}

pub async fn handle(
    State(p): State<Portal>,
    Path(path): Path<String>,
    method: Method,
    h: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let token = bearer(&h);
    let auth = if h.get("x-portal-passive").is_some_and(|v| v == "1") {
        access::authenticate_passive(&p, token).await
    } else {
        access::authenticate(&p, token).await
    };
    let Ok(a) = auth else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error":"Sign in required"})),
        )
            .into_response();
    };
    let value = if body.is_empty() {
        json!({})
    } else if let Ok(v) = serde_json::from_slice(&body) {
        v
    } else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !value.is_object() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let parts = path.split('/').collect::<Vec<_>>();
    if let ["backups", id] = parts.as_slice()
        && method == Method::GET
    {
        if !a.admin || !a.allowed("", "", "", authorization::Action::Backup) {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({"error":"Access denied"})),
            )
                .into_response();
        }
        if !a.recent() {
            return reauthenticate();
        }
        return match backup::read(&p, id) {
            Ok(bytes) => bytes.into_response(),
            Err(_) => StatusCode::NOT_FOUND.into_response(),
        };
    }
    match request(&p, &a, token, method, &parts, &value).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => error_response(e),
    }
}

pub(super) fn error_response(e: anyhow::Error) -> Response {
    use PortalError::*;
    let (code, msg) = match e.downcast_ref::<PortalError>() {
        Some(SignInAgain) => return reauthenticate(),
        Some(Busy) => (409, "Workspace busy"),
        Some(RevisionConflict | RequestConflict) => (409, "Revision conflict"),
        Some(NotFound) => (404, "Not found"),
        Some(WorkspaceUnavailable) => (503, "Workspace unavailable"),
        Some(OrganizationUnavailable) => (503, "portal.organizationUnavailable"),
        Some(PairRejected) => (403, "portal.pairRejected"),
        Some(OrgSessionRejected) => (403, "portal.orgSessionRejected"),
        Some(InvalidEnrollmentName) => (400, "portal.invalidEnrollmentName"),
        Some(EnrollmentGone) => (409, "portal.enrollmentGone"),
        Some(
            ConfigurationAccessDenied
            | PermissionDeniedOrInvalidSelection
            | AdminRequired
            | AuditDenied
            | Denied,
        ) => (403, "Access denied"),
        None => (400, "Request refused"),
    };
    (
        StatusCode::from_u16(code).unwrap(),
        Json(json!({"error":msg})),
    )
        .into_response()
}
async fn request(
    p: &Portal,
    a: &Actor,
    token: &str,
    method: Method,
    path: &[&str],
    q: &Value,
) -> Result<Value> {
    match (method.clone(), path) {
        (Method::GET, ["me"]) => {
            let cfg = p.effective().await?;
            let mut intervals =
                json!({"active":2,"background":15,"heartbeat":10,"offline":30,"reconnect":60});
            if cfg["intervals"].is_object() {
                workspaces::merge(&mut intervals, cfg["intervals"].clone())
            }
            Ok(
                json!({"id":a.id,"name":a.name,"admin":a.admin,"audit":a.allowed("","","",authorization::Action::Audit),"team":p.team,"organization":cfg["organization"],"intervals":intervals,"cache_ttl":cfg["cache_ttl"].as_u64().unwrap_or(0),"workspace_edit":cfg["workspace_edit"]==true}),
            )
        }
        (Method::GET, ["workspaces"]) => {
            let mut rows = registry::entries(p)
                .await?
                .iter()
                .filter(|w| a.visible(text(&w["id"])))
                .map(registry::public)
                .collect::<Vec<_>>();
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
        (Method::POST, ["workspaces"]) => registry::save(p, a, q, false).await,
        (Method::DELETE, ["workspaces", id]) => registry::remove(p, a, id).await,
        (Method::GET, ["workspaces", id]) if id.contains('~') => {
            organizations::proxy(p, a, id, RemoteCollection::Workspaces, "", None).await
        }
        (Method::GET, ["workspaces", id]) => {
            let e = registry::entry(p, a, id).await?;
            let result = engine::execute(p, a, &e, &json!({"action":Op::Status})).await;
            let state = match &result {
                Ok(v)
                    if workspaces::items(&v["services"])
                        .any(|s| s["health"] == workspaces::Health::Unhealthy.as_ref()) =>
                {
                    Availability::Unhealthy
                }
                Ok(_) => Availability::Online,
                Err(_) => Availability::Offline,
            };
            history::observe(p, a, id, state).await?;
            result.context(PortalError::WorkspaceUnavailable)
        }
        (Method::POST, ["workspaces", id, kind @ ("query" | "operations")]) if id.contains('~') => {
            organizations::proxy(
                p,
                a,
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
            engine::execute(p, a, &e, q).await
        }
        (Method::POST, ["workspaces", id, "operations"]) => {
            operations::submit(p, a, token, id, q).await
        }
        (Method::POST, ["operations", "bulk"]) => operations::bulk(p, a, token, q).await,
        (Method::POST, ["operations", id, action]) => {
            let action = action
                .parse::<portal_domain::ReviewAction>()
                .map_err(|_| anyhow::anyhow!(PortalError::NotFound))?;
            if id.contains('~') {
                organizations::proxy(
                    p,
                    a,
                    id,
                    RemoteCollection::Operations,
                    &format!("/{action}"),
                    Some(q),
                )
                .await
            } else {
                operations::update(p, a, id, action, q).await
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
        (Method::GET, ["config"]) => config::handle(p, a, None, false, None).await,
        (Method::GET, ["config", "history"]) => config::handle(p, a, None, true, None).await,
        (Method::POST, ["config"]) => config::handle(p, a, None, false, Some(q)).await,
        (Method::GET, ["workspaces", id, "config"]) => {
            config::handle(p, a, Some(id), false, None).await
        }
        (Method::GET, ["workspaces", id, "config", "history"]) => {
            config::handle(p, a, Some(id), true, None).await
        }
        (Method::POST, ["workspaces", id, "config"]) => {
            config::handle(p, a, Some(id), false, Some(q)).await
        }
        (Method::GET | Method::POST, ["backups"]) => {
            ensure!(
                a.admin && a.allowed("", "", "", authorization::Action::Backup),
                PortalError::Denied
            );
            if method == Method::GET {
                return Ok(json!(backup::list(p)?));
            }
            ensure!(a.recent(), PortalError::SignInAgain);
            p.audit(a, AuditEvent::Backup, "portal", AuditOutcome::Requested)
                .await?;
            let meta = backup::create(p).await?;
            p.audit(a, AuditEvent::Backup, "portal", AuditOutcome::Succeeded)
                .await?;
            Ok(meta)
        }
        (Method::GET, ["system"]) if a.admin => {
            super::system_metric::SystemMetric::snapshot(p).await
        }
        _ => anyhow::bail!(PortalError::NotFound),
    }
}
