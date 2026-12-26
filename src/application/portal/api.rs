use super::{
    Actor, Portal, access, backup, config, engine, history, now, operations, organizations,
    registry,
};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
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
    match request(&p, &a, token, method.as_str(), &parts, &value).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            let (code, msg) = match e.to_string().as_str() {
                "sign in again" => return reauthenticate(),
                "busy" => (409, "Workspace busy"),
                "revision conflict" | "request conflict" => (409, "Revision conflict"),
                "not found" => (404, "Not found"),
                "workspace unavailable" | "organization unavailable" => {
                    (503, "Workspace unavailable")
                }
                "configuration access denied"
                | "permission denied or invalid selection"
                | "admin required"
                | "audit denied"
                | "denied" => (403, "Access denied"),
                _ => (400, "Request refused"),
            };
            (
                StatusCode::from_u16(code).unwrap(),
                Json(json!({"error":msg})),
            )
                .into_response()
        }
    }
}
async fn request(
    p: &Portal,
    a: &Actor,
    token: &str,
    method: &str,
    path: &[&str],
    q: &Value,
) -> Result<Value> {
    match (method, path) {
        ("GET", ["me"]) => {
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
        ("GET", ["workspaces"]) => {
            let mut rows = registry::entries(p)
                .await?
                .iter()
                .filter(|w| a.visible(text(&w["id"])))
                .map(registry::public)
                .collect::<Vec<_>>();
            organizations::merge(p, &mut rows, "workspaces").await;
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
        ("POST", ["workspaces"]) => registry::save(p, a, q, false).await,
        ("DELETE", ["workspaces", id]) => registry::remove(p, a, id).await,
        ("GET", ["workspaces", id]) if id.contains('~') => {
            organizations::proxy(p, a, id, "workspaces", "", None).await
        }
        ("GET", ["workspaces", id]) => {
            let e = registry::entry(p, a, id).await?;
            let result = engine::execute(p, a, &e, &json!({"action":Op::Status})).await;
            let state = match &result {
                Ok(v) if workspaces::items(&v["services"]).any(|s| s["health"] == "unhealthy") => {
                    "unhealthy"
                }
                Ok(_) => "online",
                Err(_) => "offline",
            };
            history::observe(p, a, id, state).await?;
            result.context("workspace unavailable")
        }
        ("POST", ["workspaces", id, kind @ ("query" | "operations")]) if id.contains('~') => {
            organizations::proxy(p, a, id, "workspaces", &format!("/{kind}"), Some(q)).await
        }
        ("POST", ["workspaces", id, "query"]) => {
            ensure!(
                matches!(
                    text(&q["action"]).parse::<Op>(),
                    Ok(Op::Logs | Op::Placement | Op::Status | Op::Runtime | Op::Variables)
                ),
                "denied"
            );
            let e = registry::entry(p, a, id).await?;
            engine::execute(p, a, &e, q).await
        }
        ("POST", ["workspaces", id, "operations"]) => operations::submit(p, a, token, id, q).await,
        ("POST", ["operations", "bulk"]) => operations::bulk(p, a, token, q).await,
        ("POST", ["operations", id, action @ ("approve" | "cancel")]) => {
            if id.contains('~') {
                organizations::proxy(p, a, id, "operations", &format!("/{action}"), Some(q)).await
            } else {
                operations::update(p, a, id, action, q).await
            }
        }
        ("GET", [kind @ ("operations" | "audit" | "notifications")]) => {
            let mut rows = history::list(
                p,
                a,
                if *kind == "operations" {
                    "operation"
                } else {
                    kind
                },
            )
            .await?;
            if *kind != "notifications" {
                organizations::merge(p, rows.as_array_mut().unwrap(), kind).await;
            }
            Ok(rows)
        }
        ("POST", ["notifications", id]) => history::mark(p, a, id).await,
        ("GET", ["preferences"]) => Ok(p.db.get("preferences", &a.id).await?.unwrap_or(json!({}))),
        ("PUT", ["preferences"]) => {
            p.db.put("preferences", &a.id, q).await?;
            Ok(q.clone())
        }
        ("GET", ["organizations"]) => organizations::list(p).await,
        ("POST", ["organizations"]) => organizations::save(p, q).await,
        ("DELETE", ["organizations", id]) => {
            organizations::session(p, id, None).await?;
            p.db.remove("organization", id).await?;
            Ok(json!({}))
        }
        ("POST", ["organizations", id, "session"]) => {
            organizations::session(p, id, Some(text(&q["code"]))).await
        }
        ("DELETE", ["organizations", id, "session"]) => organizations::session(p, id, None).await,
        ("GET", ["config"]) => config::handle(p, a, None, false, None).await,
        ("GET", ["config", "history"]) => config::handle(p, a, None, true, None).await,
        ("POST", ["config"]) => config::handle(p, a, None, false, Some(q)).await,
        ("GET", ["workspaces", id, "config"]) => config::handle(p, a, Some(id), false, None).await,
        ("GET", ["workspaces", id, "config", "history"]) => {
            config::handle(p, a, Some(id), true, None).await
        }
        ("POST", ["workspaces", id, "config"]) => {
            config::handle(p, a, Some(id), false, Some(q)).await
        }
        ("GET" | "POST", ["backups"]) => {
            ensure!(
                a.admin && a.allowed("", "", "", authorization::Action::Backup),
                "denied"
            );
            if method == "GET" {
                return Ok(json!(backup::list(p)?));
            }
            ensure!(a.recent(), "sign in again");
            p.audit(a, "backup", "portal", "requested").await?;
            let meta = backup::create(p).await?;
            p.audit(a, "backup", "portal", "succeeded").await?;
            Ok(meta)
        }
        ("GET", ["system"]) if a.admin => system(p).await,
        _ => anyhow::bail!("not found"),
    }
}
pub async fn system(p: &Portal) -> Result<Value> {
    let ops = p.db.list("operation").await?;
    Ok(
        json!({"version":env!("CARGO_PKG_VERSION"),"protocol":1,"uptime":now()-p.started,"database":if p.db.postgres{"PostgreSQL"}else{"SQLite"},"workspaces":registry::entries(p).await?.len(),"operations":ops.len(),"running":ops.iter().filter(|r|r["status"]=="running").count(),"queued":ops.iter().filter(|r|r["status"]=="pending").count(),"subscriptions":p.events.receiver_count()}),
    )
}
