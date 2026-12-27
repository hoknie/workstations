use super::super::directory::{key, resolve, user};
use crate::portal::access::policies::directory_view::DirectoryView;
use crate::portal::{Portal, now};
use anyhow::{Context, Result};
use authorization::GrantKey;
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};

pub(in crate::portal::access) async fn effective(
    p: &Portal,
    cfg: &Value,
    input: &Value,
) -> Result<Value> {
    let subject = key(input)?;
    let account = user(p, cfg, subject).await?.context("unknown user")?;
    let last =
        p.db.list(RecordKind::Sessions)
            .await?
            .into_iter()
            .filter(|v| {
                v["user"] == subject
                    && v["issuer"] == cfg["oidc"]["issuer"]
                    && v["expires"].as_i64().is_some_and(|e| e > now())
            })
            .max_by_key(|v| v["created"].as_i64());
    let external = last.map(|s| s["groups"].clone()).unwrap_or_default();
    let actor = resolve(
        DirectoryView {
            portal: p,
            settings: cfg,
        },
        &account,
        &external,
    )
    .await?;
    let attr = |key: &str| input[key].as_str().unwrap_or_default();
    let d = actor.decision(
        attr(GrantKey::Workspace.as_ref()),
        attr(GrantKey::Profile.as_ref()),
        attr(GrantKey::Resource.as_ref()),
        attr("action"),
    );
    Ok(json!({"allowed":d.allowed(),"allowed_by":d.allowed_by,"denied_by":d.denied_by}))
}
