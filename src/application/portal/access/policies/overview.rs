use super::{directory::key, directory_view::DirectoryView};
use crate::portal::access::AdminKind;
use crate::portal::{Actor, Portal};
use anyhow::{Result, ensure};
use authorization::Action;
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use strum::VariantArray;
pub(in crate::portal::access) async fn rows(
    directory: DirectoryView<'_>,
    kind: AdminKind,
    only: Option<&str>,
) -> Result<Vec<Value>> {
    let mut data = directory.list(kind).await?;
    if let Some(subject) = only {
        data.retain(|r| r["user"] == subject);
    }
    for row in &mut data {
        let touch = if matches!(kind, AdminKind::Sessions | AdminKind::Tokens) {
            directory
                .portal
                .db
                .get(RecordKind::Touch, key(row)?)
                .await?
        } else {
            None
        };
        if let Some(map) = row.as_object_mut() {
            map.remove("digest");
            map.remove("parent");
            if kind == AdminKind::Sessions {
                map.remove("groups");
            }
            if let Some(value) = touch {
                map.insert("last_used".into(), value["last_used"].clone());
            }
        }
    }
    Ok(data)
}

pub(in crate::portal::access) async fn overview(p: &Portal, actor: &Actor) -> Result<Value> {
    ensure!(actor.admin, "access denied");
    let mut result = json!({"actions": Action::assignable()});
    let cfg = p.settings().await?;
    let directory = DirectoryView {
        portal: p,
        settings: &cfg,
    };
    for &kind in AdminKind::VARIANTS {
        if kind.permitted(actor) {
            result[kind.as_ref()] = json!(rows(directory, kind, None).await?);
        }
    }
    if p.configuration.team && AdminKind::Tokens.permitted(actor) {
        result["enrollments"] = crate::portal::enrollments::pending(p).await?;
    }
    Ok(result)
}
