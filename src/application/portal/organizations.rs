use super::{Actor, Portal, history::fresh_id, registry::endpoint};
use anyhow::{Context, Result, ensure};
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
                .list("organization")
                .await?
                .iter()
                .any(|o| o["url"] == url),
        "missing name or duplicate organization"
    );
    let entry = json!({"name":name,"url":url,"id":id});
    p.db.put("organization", &id, &entry).await?;
    Ok(entry)
}
pub async fn list(p: &Portal) -> Result<Value> {
    ensure!(!p.team, "personal mode only");
    let mut rows = p.db.list("organization").await?;
    for row in &mut rows {
        row["connected"] = json!(p.db.get("org_session", text(&row["id"])).await?.is_some());
    }
    Ok(json!(rows))
}
pub async fn session(p: &Portal, id: &str, code: Option<&str>) -> Result<Value> {
    ensure!(!p.team, "personal mode only");
    let entry =
        p.db.get("organization", id)
            .await?
            .context("unknown organization")?;
    if let Some(code) = code {
        let data = fetch(p, &entry, "redeem", "", Some(&json!({"code":code}))).await?;
        let token = data["token"].as_str().context("invalid response")?;
        let me = fetch(p, &entry, "me", token, None).await?;
        ensure!(me["team"] == true, "expected team");
        p.db.put(
            "org_session",
            id,
            &json!({"id":fresh_id(),"token":token,"user":me["id"],"cache_ttl":me["cache_ttl"]}),
        )
        .await?;
    } else if let Some(row) = p.db.take("org_session", id).await? {
        p.db.remove("org_catalog", &format!("{}:{}", id, row["user"]))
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
    let mut response = builder.send().await?;
    if response.status() == 401 && !token.is_empty() {
        let id = text(&org["id"]);
        if let Some(current) = p.db.get("org_session", id).await?
            && current["token"] == token
        {
            p.db.remove("org_session", id).await?;
            p.db.remove("org_catalog", &format!("{}:{}", id, current["user"]))
                .await?;
        }
    }
    match response.status().as_u16() {
        401 | 403 => anyhow::bail!("denied"),
        404 => anyhow::bail!("not found"),
        409 => anyhow::bail!("busy"),
        _ => ensure!(response.status().is_success(), "organization unavailable"),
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
pub async fn merge(p: &Portal, rows: &mut Vec<Value>, kind: &str) {
    if p.team {
        return;
    }
    let Ok(orgs) = p.db.list("organization").await else {
        return;
    };
    let mut requests = tokio::task::JoinSet::new();
    for org in orgs {
        let p = p.clone();
        let kind = kind.to_owned();
        requests.spawn(async move {
            let id = text(&org["id"]);
            let session = p.db.get("org_session", id).await?.context("signed out")?;
            let token = text(&session["token"]);
            let mut ttl = session["cache_ttl"].as_u64().unwrap_or(0);
            let cache = format!("{}:{}", id, session["user"]);
            let timeout = std::time::Duration::from_secs(5);
            let answer = tokio::time::timeout(timeout, fetch(&p, &org, &kind, token, None)).await;
            let data = match answer {
                Ok(Ok(data)) => {
                    if kind == "workspaces" {
                        let me = tokio::time::timeout(timeout, fetch(&p, &org, "me", token, None))
                            .await??;
                        ttl = me["cache_ttl"].as_u64().unwrap_or(0);
                        if ttl > 0 {
                            let record = json!({
                                "id": cache, "until": super::now() + ttl.min(86400) as i64,
                                "token_id": session["id"], "entries": data
                            });
                            p.db.put("org_catalog", &cache, &record).await?;
                        } else {
                            p.db.remove("org_catalog", &cache).await?;
                        }
                    }
                    data
                }
                Ok(Err(e)) if matches!(e.to_string().as_str(), "denied" | "not found") => {
                    return Err(e);
                }
                _ if kind == "workspaces" && ttl > 0 => {
                    let cached = p.db.get("org_catalog", &cache).await?.context("offline")?;
                    ensure!(
                        cached["until"].as_i64().unwrap_or(0) > super::now()
                            && cached["token_id"] == session["id"],
                        "expired"
                    );
                    cached["entries"].clone()
                }
                _ => anyhow::bail!("organization unavailable"),
            };
            ensure!(
                p.db.get("org_session", id).await?.as_ref() == Some(&session),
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
    kind: &str,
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
        p.db.get("organization", org)
            .await?
            .context("unknown organization")?;
    let session =
        p.db.get("org_session", org)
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
        p.db.get("org_session", org).await?.as_ref() == Some(&session),
        "session changed"
    );
    if r["workspace"].is_string() {
        r["workspace"] = json!(format!("{org}~{}", text(&r["workspace"])));
        r["id"] = json!(format!("{org}~{}", text(&r["id"])));
    }
    Ok(r)
}
