use super::RemoteCollection;
use super::{Actor, Portal, history::fresh_id, registry::endpoint};
use crate::portal::PortalError;
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::valid_id;
use serde_json::{Value, json};
use workspaces::text;

pub async fn save(p: &Portal, v: &Value) -> Result<Value> {
    ensure!(!p.team, "personal mode only");
    let url = endpoint(text(&v["url"]))?.origin().ascii_serialization();
    let id = fresh_id();
    let name = text(&v["name"]).trim();
    ensure!(
        !name.is_empty()
            && !p
                .db
                .list(RecordKind::Organization)
                .await?
                .iter()
                .any(|o| o["url"] == url),
        "missing name or duplicate organization"
    );
    let entry = json!({"name":name,"url":url,"id":id});
    p.db.put(RecordKind::Organization, &id, &entry).await?;
    Ok(entry)
}
pub async fn list(p: &Portal) -> Result<Value> {
    ensure!(!p.team, "personal mode only");
    let mut rows = p.db.list(RecordKind::Organization).await?;
    for row in &mut rows {
        row["connected"] = json!(
            p.db.get(RecordKind::OrgSession, text(&row["id"]))
                .await?
                .is_some()
        );
    }
    Ok(json!(rows))
}
pub async fn session(p: &Portal, id: &str, code: Option<&str>) -> Result<Value> {
    ensure!(!p.team, "personal mode only");
    let entry =
        p.db.get(RecordKind::Organization, id)
            .await?
            .context("unknown organization")?;
    if let Some(code) = code {
        let code = code.trim();
        ensure!(
            !code
                .split_once('.')
                .is_some_and(|(prefix, _)| prefix.parse::<super::engine::TicketKind>().is_ok()),
            PortalError::AgentTokenInsteadOfCode
        );
        ensure!(!code.is_empty(), PortalError::PairRejected);
        let data = fetch(p, &entry, "redeem", "", Some(&json!({"code":code}))).await?;
        let token = data["token"].as_str().context("invalid response")?;
        let me = fetch(p, &entry, "me", token, None).await?;
        ensure!(me["team"] == true, "expected team");
        p.db.put(
            RecordKind::OrgSession,
            id,
            &json!({"id":fresh_id(),"token":token,"user":me["id"],"cache_ttl":me["cache_ttl"]}),
        )
        .await?;
    } else if let Some(row) = p.db.take(RecordKind::OrgSession, id).await? {
        p.db.remove(RecordKind::OrgCatalog, &format!("{}:{}", id, row["user"]))
            .await?;
        let _ = fetch(p, &entry, "logout", text(&row["token"]), Some(&json!({}))).await;
    }
    Ok(json!({"connected":code.is_some()}))
}
async fn fetch(
    p: &Portal,
    org: &Value,
    path: &str,
    token: &str,
    body: Option<&Value>,
) -> Result<Value> {
    let url = format!("{}/api/portal/{path}", text(&org["url"]));
    let mut builder = if let Some(b) = body {
        let request = p.client.post(url).json(b);
        if path.ends_with("/query") {
            request.header("X-Portal-Passive", "1")
        } else {
            request
        }
    } else {
        p.client.get(url).header("X-Portal-Passive", "1")
    };
    if !token.is_empty() {
        builder = builder.bearer_auth(token)
    }
    let mut response = builder
        .send()
        .await
        .context(PortalError::OrganizationUnavailable)?;
    if response.status() == 401 && !token.is_empty() {
        let id = text(&org["id"]);
        if let Some(current) = p.db.get(RecordKind::OrgSession, id).await?
            && current["token"] == token
        {
            p.db.remove(RecordKind::OrgSession, id).await?;
            p.db.remove(
                RecordKind::OrgCatalog,
                &format!("{}:{}", id, current["user"]),
            )
            .await?;
        }
    }
    match response.status().as_u16() {
        401 | 403 if path == "redeem" => anyhow::bail!(PortalError::PairRejected),
        401 | 403 if path == "me" => anyhow::bail!(PortalError::OrgSessionRejected),
        401 | 403 => anyhow::bail!(PortalError::Denied),
        404 => anyhow::bail!(PortalError::NotFound),
        409 => anyhow::bail!(PortalError::Busy),
        _ => ensure!(
            response.status().is_success(),
            PortalError::OrganizationUnavailable
        ),
    }
    let mut bytes = vec![];
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            chunk.len() + bytes.len() <= 16 * 1024 * 1024,
            "response too large"
        );
        bytes.extend(chunk);
    }
    Ok(serde_json::from_slice(&bytes)?)
}
pub async fn merge(p: &Portal, rows: &mut Vec<Value>, kind: RemoteCollection) {
    if p.team {
        return;
    }
    let Ok(orgs) = p.db.list(RecordKind::Organization).await else {
        return;
    };
    let mut requests = tokio::task::JoinSet::new();
    for org in orgs {
        let p = p.clone();
        requests.spawn(async move {
            let id = text(&org["id"]);
            let session =
                p.db.get(RecordKind::OrgSession, id)
                    .await?
                    .context("signed out")?;
            let token = text(&session["token"]);
            let mut ttl = session["cache_ttl"].as_u64().unwrap_or(0);
            let cache = format!("{}:{}", id, session["user"]);
            let timeout = std::time::Duration::from_secs(5);
            let answer =
                tokio::time::timeout(timeout, fetch(&p, &org, kind.as_ref(), token, None)).await;
            let data = match answer {
                Ok(Ok(data)) => {
                    if kind == RemoteCollection::Workspaces {
                        let me = tokio::time::timeout(timeout, fetch(&p, &org, "me", token, None))
                            .await??;
                        ttl = me["cache_ttl"].as_u64().unwrap_or(0);
                        if ttl > 0 {
                            let record = json!({
                                "id": cache, "until": super::now() + ttl.min(86400) as i64,
                                "token_id": session["id"], "entries": data
                            });
                            p.db.put(RecordKind::OrgCatalog, &cache, &record).await?;
                        } else {
                            p.db.remove(RecordKind::OrgCatalog, &cache).await?;
                        }
                    }
                    data
                }
                Ok(Err(e))
                    if matches!(
                        e.downcast_ref::<PortalError>(),
                        Some(PortalError::Denied | PortalError::NotFound)
                    ) =>
                {
                    return Err(e);
                }
                _ if kind == RemoteCollection::Workspaces && ttl > 0 => {
                    let cached =
                        p.db.get(RecordKind::OrgCatalog, &cache)
                            .await?
                            .context("offline")?;
                    ensure!(
                        cached["until"].as_i64().unwrap_or(0) > super::now()
                            && cached["token_id"] == session["id"],
                        "expired"
                    );
                    cached["entries"].clone()
                }
                _ => anyhow::bail!(PortalError::OrganizationUnavailable),
            };
            ensure!(
                p.db.get(RecordKind::OrgSession, id).await?.as_ref() == Some(&session),
                "session changed"
            );
            let mut entries = Vec::new();
            for mut v in data
                .as_array()
                .context("invalid organization")?
                .iter()
                .cloned()
            {
                if !valid_id(text(&v["id"])) {
                    continue;
                }
                v["id"] = json!(format!("{id}~{}", text(&v["id"])));
                if let Some(w) = v["workspace"].as_str() {
                    v["workspace"] = json!(format!("{id}~{w}"))
                }
                v["organization_id"] = org["id"].clone();
                v["organization"] = org["name"].clone();
                v["cache_ttl"] = json!(ttl);
                v["organization_user"] = session["user"].clone();
                entries.push(v);
            }
            Ok::<_, anyhow::Error>(entries)
        });
    }
    while let Some(result) = requests.join_next().await {
        if let Ok(Ok(entries)) = result {
            rows.extend(entries)
        }
    }
}
pub async fn proxy(
    p: &Portal,
    a: &Actor,
    composite: &str,
    kind: RemoteCollection,
    suffix: &str,
    body: Option<&Value>,
) -> Result<Value> {
    ensure!(!p.team && a.admin, "personal mode only");
    let (org, id) = composite.split_once('~').context("invalid id")?;
    ensure!(
        valid_id(org)
            && valid_id(id)
            && matches!(
                suffix,
                "" | "/query" | "/operations" | "/approve" | "/cancel"
            ),
        "invalid selector"
    );
    let entry =
        p.db.get(RecordKind::Organization, org)
            .await?
            .context("unknown organization")?;
    let session =
        p.db.get(RecordKind::OrgSession, org)
            .await?
            .context("not signed in")?;
    let mut r = fetch(
        p,
        &entry,
        &format!("{kind}/{id}{suffix}"),
        text(&session["token"]),
        body,
    )
    .await?;
    ensure!(
        p.db.get(RecordKind::OrgSession, org).await?.as_ref() == Some(&session),
        "session changed"
    );
    if r["workspace"].is_string() {
        r["workspace"] = json!(format!("{org}~{}", text(&r["workspace"])));
        r["id"] = json!(format!("{org}~{}", text(&r["id"])));
    }
    Ok(r)
}
