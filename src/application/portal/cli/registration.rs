use super::{config, lifecycle, manage::Manage, object::Object};
use crate::portal::{Actor, Portal, access, organizations, registry};
use anyhow::{Context, Result, ensure};
use infrastructure::providers::application_state::ApplicationState;
use serde_json::{Value, json};
use workspaces::text;

pub(super) async fn registry_command(p: &Portal, m: Manage, team: bool) -> Result<Value> {
    let a = Actor::root();
    if m.action == "list" {
        return if team {
            organizations::list(p).await
        } else {
            Ok(json!(
                registry::entries(p)
                    .await?
                    .iter()
                    .map(registry::public)
                    .collect::<Vec<_>>()
            ))
        };
    }
    let target = m.target.unwrap_or_default();
    if m.action == "remove" {
        if team {
            organizations::session(p, &target, None).await?;
            p.db.remove("organization", &target).await?;
            return Ok(json!({"removed":target}));
        }
        return registry::remove(p, &a, &target).await;
    }
    if team {
        ensure!(
            m.action == "add",
            "remove and add the organization to change its origin"
        );
        let url = m.url.unwrap_or(target);
        let name = m.name.unwrap_or_else(|| url.clone());
        return organizations::save(p, &json!({"name":name,"url":url})).await;
    }
    let mut data = json!({"name":m.name,"owner":m.owner,"environment":m.environment,"description":m.description,"url":m.url,"path":m.path,"token":m.token});
    if m.action == "update" {
        ensure!(
            p.db.get("workspace", &target).await?.is_some(),
            "unknown registration"
        );
        data["id"] = json!(target)
    } else if !target.is_empty() {
        data["path"] = json!(target)
    }
    registry::save(p, &a, &data, true).await
}
pub(super) async fn manage(p: &Portal, kind: &str, o: Object) -> Result<Value> {
    ensure!(p.team, "use --team on the organization host");
    let value = match o.value {
        Some(v) if o.action == "save" => serde_json::from_str::<Value>(&v)?,
        Some(id) => json!({"id":id}),
        None => json!({}),
    };
    access::manage(
        p,
        &Actor::root(),
        &json!({"kind":kind,"action":o.action,"value":value}),
    )
    .await
}

pub(crate) async fn from_dashboard(station: &ApplicationState, register: bool) -> Result<Value> {
    if station.preview {
        return Ok(json!({"available":false}));
    }
    let (home, _) = config::paths(None, false)?;
    let Ok(link) = lifecycle::control(&home, "url").await else {
        return Ok(json!({"available":false}));
    };
    if register {
        let path = station.paths.config.canonicalize()?;
        let loaded = ApplicationState::load(&path, None, station.mode.clone(), Default::default())?;
        ensure!(
            loaded.paths.state == station.paths.state,
            "use CLI to add a non-default workspace"
        );
        ensure!(
            lifecycle::control(
                &home,
                &format!("register {}", path.to_str().context("invalid path")?)
            )
            .await?
                == "ok",
            "registration failed"
        )
    }
    Ok(json!({"available":true,"url":link,"registered":register}))
}
pub(super) async fn register(p: &Portal, path: &str) -> Result<()> {
    let canonical = std::path::Path::new(path).canonicalize()?;
    if registry::entries(p)
        .await?
        .iter()
        .any(|w| std::path::Path::new(text(&w["path"])) == canonical)
    {
        return Ok(());
    }
    registry::save(p, &Actor::root(), &json!({"path":canonical}), true).await?;
    Ok(())
}
