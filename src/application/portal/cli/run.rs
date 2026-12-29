use super::{
    Options,
    access::Access,
    action::Action,
    catalog::Catalog,
    config, lifecycle,
    maintenance::Maintenance,
    process::PortalProcess::{Common, Serve},
    registration,
};
use crate::lifecycle::{browser::Browser, process::Process};
use crate::portal::types::startup::PortalStartup;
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
    let daemon = matches!(opt.action, Action::Daemon(_));
    let mode = crate::lifecycle::mode::Mode::resolve(daemon, opt.foreground)?;
    let action = opt.action.into_action();
    let team = opt.team
        || matches!(
            action,
            Action::Process(Serve) | Action::Access(Access::Recover)
        );
    let explicit = custom.is_some();
    let (home, path) = config::paths(custom, team)?;
    let background =
        crate::lifecycle::background::Background::new(&lifecycle::socket(&home), daemon);
    let shutdown = async || lifecycle::stop(&home).await;
    match &action {
        Action::Mcp { workspace } => {
            ensure!(
                !json && !explicit && opt.port.is_none() && !opt.foreground,
                "use the running Portal with mcp"
            );
            return crate::portal::mcp::bridge(&lifecycle::socket(&home), workspace, team);
        }
        Action::Daemon(setting) => return background.configure(*setting),
        Action::Config(action) => return config::setup(&path, *action),
        Action::Catalog(Catalog::Join {
            url,
            workspace,
            token,
        }) => return engine::join(url, workspace, token.as_deref()).await,
        Action::Browser(Browser::Pair) => {
            ensure!(!team, "team portals require SSO");
            let code = lifecycle::control(&home, super::PortalCommand::Pair.as_ref())
                .await
                .context("run ws portal process start first")?;
            return crate::browser::print_code(&code);
        }
        Action::Process(Common(Process::Status)) => {
            let url = lifecycle::query(&home, super::PortalCommand::Url).await?;
            background.status(url.is_some(), json)?;
            if daemon {
                return Ok(());
            }
            return config::output(json!({"running":url.is_some(),"url":url}), json);
        }
        Action::Process(Common(Process::Stop)) => {
            return background.stop(shutdown).await.map(|_| ());
        }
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
    if let Action::Process(process) = action {
        let restart = matches!(process, Common(Process::Restart));
        if mode == crate::lifecycle::mode::Mode::Foreground || matches!(process, Serve) {
            if restart {
                lifecycle::stop(&home).await?;
            }
            return lifecycle::foreground(
                PortalStartup {
                    home,
                    path,
                    cfg,
                    team,
                },
                port,
            )
            .await;
        }
        let url = background
            .start(
                lifecycle::command(&path, team, port)?,
                restart,
                async || lifecycle::query(&home, super::PortalCommand::Link).await,
                shutdown,
            )
            .await?;
        if json {
            return config::output(json!({"url":url}), true);
        }
        if !team && crate::browser::interactive() {
            let code = lifecycle::control(&home, super::PortalCommand::Pair.as_ref()).await?;
            crate::browser::launch(&url, &code);
        } else {
            println!("{url}");
        }
        return Ok(());
    }
    let url = if let Ok(s) = lifecycle::control(&home, super::PortalCommand::Url.as_ref()).await {
        s.trim_end_matches('/').to_string()
    } else {
        lifecycle::origin(&cfg, (std::net::Ipv4Addr::LOCALHOST, port).into())?
    };
    let p = Portal::new(
        PortalStartup {
            home,
            path,
            cfg,
            team,
        },
        url,
    )
    .await?;
    let result = match action {
        Action::Catalog(Catalog::Workspace(m)) => {
            registration::registry_command(&p, m, false).await?
        }
        Action::Catalog(Catalog::Organization(m)) => {
            registration::registry_command(&p, m, true).await?
        }
        Action::Catalog(Catalog::Login {
            id,
            code: Some(code),
        }) => organizations::session(&p, &id, Some(&code)).await?,
        Action::Catalog(Catalog::Login { id, code: None }) => {
            let org =
                p.db.get(RecordKind::Organization, &id)
                    .await?
                    .context("unknown organization")?;
            json!({"url":text(&org["url"])})
        }
        Action::Catalog(Catalog::Logout { id }) => organizations::session(&p, &id, None).await?,
        Action::Access(Access::Recover) => json!({"url":access::bootstrap(&p).await?}),
        Action::Maintenance(Maintenance::Backup) => backup::create(&p).await?,
        Action::Maintenance(Maintenance::Restore { file, confirm }) => {
            ensure!(
                confirm,
                "review the backup and pass --confirm to replace Portal state"
            );
            let _lock = lifecycle::lock(&p.configuration.home)?;
            backup::restore(&p, &file).await?;
            json!({"restored":true})
        }
        Action::Maintenance(Maintenance::Audit { format }) => {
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
        Action::Access(Access::User(v)) => {
            registration::manage(&p, access::AdminKind::Users, v).await?
        }
        Action::Access(Access::Group(v)) => {
            registration::manage(&p, access::AdminKind::Groups, v).await?
        }
        Action::Access(Access::Role(v)) => {
            registration::manage(&p, access::AdminKind::Roles, v).await?
        }
        Action::Access(Access::Token(v)) => {
            registration::manage(&p, access::AdminKind::Tokens, v).await?
        }
        Action::Access(Access::Invitation(v)) => {
            registration::manage(&p, access::AdminKind::Invitations, v).await?
        }
        _ => unreachable!(),
    };
    config::output(result, json)
}
