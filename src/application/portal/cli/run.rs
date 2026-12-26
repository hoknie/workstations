use super::{Options, action::Action, config, lifecycle, registration};
use crate::portal::{Actor, Portal, access, backup, engine, history, organizations};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::path::PathBuf;
use workspaces::text;
fn csv(v: &Value) -> String {
    let mut s = v
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string());
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        s.insert(0, '\'')
    }
    format!("\"{}\"", s.replace('"', "\"\""))
}
pub(crate) async fn run(opt: Options, custom: Option<PathBuf>, json: bool) -> Result<()> {
    let action = opt.action.unwrap_or(Action::Start);
    let team = opt.team || matches!(action, Action::Serve | Action::Recover);
    let explicit = custom.is_some();
    let (home, path) = config::paths(custom, team)?;
    match &action {
        Action::Init => return config::init(&path),
        Action::Config { action } => return config::setup(&path, *action),
        Action::Join {
            url,
            workspace,
            token,
        } => return engine::join(url, workspace, token.as_deref()).await,
        Action::Status => {
            let url = lifecycle::control(&home, super::PortalCommand::Url.as_ref())
                .await
                .ok();
            return config::output(json!({"running":url.is_some(),"url":url}), json);
        }
        Action::Stop => return lifecycle::stop(&home).await,
        _ => {}
    }
    ensure!(
        !explicit || path.is_file(),
        "portal config not found: {}",
        path.display()
    );
    let cfg = ::config::load_portal(&path)?;
    let port = opt
        .port
        .or_else(|| cfg["port"].as_u64().map(|n| n as u16))
        .unwrap_or(if team { 7321 } else { 7320 });
    if matches!(action, Action::Start | Action::Restart | Action::Serve) {
        if matches!(action, Action::Restart) {
            lifecycle::stop(&home).await?;
        }
        if opt.foreground || matches!(action, Action::Serve) {
            return lifecycle::foreground(home, path, cfg, team, port).await;
        }
        let url = lifecycle::background(&home, &path, team, port).await?;
        if json {
            return config::output(json!({"url":url}), true);
        }
        println!("{url}");
        return Ok(());
    }
    let url = if let Ok(s) = lifecycle::control(&home, super::PortalCommand::Url.as_ref()).await {
        s.trim_end_matches('/').to_string()
    } else {
        lifecycle::origin(&cfg, (std::net::Ipv4Addr::LOCALHOST, port).into())?
    };
    let p = Portal::new(home, path, cfg, team, url).await?;
    let result = match action {
        Action::Workspace(m) => registration::registry_command(&p, m, false).await?,
        Action::Organization(m) => registration::registry_command(&p, m, true).await?,
        Action::Login {
            id,
            code: Some(code),
        } => organizations::session(&p, &id, Some(&code)).await?,
        Action::Login { id, code: None } => {
            let org =
                p.db.get(RecordKind::Organization, &id)
                    .await?
                    .context("unknown organization")?;
            json!({"url":text(&org["url"])})
        }
        Action::Logout { id } => organizations::session(&p, &id, None).await?,
        Action::Recover => json!({"url":access::bootstrap(&p).await?}),
        Action::Backup => backup::create(&p).await?,
        Action::Restore { file, confirm } => {
            ensure!(
                confirm,
                "review the backup and pass --confirm to replace Portal state"
            );
            let _lock = lifecycle::lock(&p.home)?;
            backup::restore(&p, &file).await?;
            json!({"restored":true})
        }
        Action::Audit { format } => {
            let list = history::list(&p, &Actor::root(), portal_domain::HistoryKind::Audit).await?;
            if format == super::AuditFormat::Csv {
                let cols = ["created", "actor", "target", "action", "outcome"];
                println!("{}", cols.join(","));
                for row in workspaces::items(&list) {
                    println!("{}", cols.map(|k| csv(&row[k])).join(","))
                }
                return Ok(());
            }
            list
        }
        Action::User(v) => registration::manage(&p, access::AdminKind::Users, v).await?,
        Action::Group(v) => registration::manage(&p, access::AdminKind::Groups, v).await?,
        Action::Role(v) => registration::manage(&p, access::AdminKind::Roles, v).await?,
        Action::Token(v) => registration::manage(&p, access::AdminKind::Tokens, v).await?,
        Action::Invitation(v) => {
            registration::manage(&p, access::AdminKind::Invitations, v).await?
        }
        _ => unreachable!(),
    };
    config::output(result, json)
}
