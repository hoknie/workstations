use super::serve;
use workspaces::Operation as Op;

use crate::cases::workspaces::execute;
use anyhow::{Result, ensure};
use clap::CommandFactory;
use infrastructure::providers::application_state::{ApplicationState, EXAMPLE};
use std::path::PathBuf;
use workspaces::{Workspace, dto::selection::Binding, fields};

use super::{
    arguments::Cli,
    binding_command::BindingCommand,
    command::Command,
    config_command::ConfigCommand,
    dashboard::Dashboard,
    output::{display, paint},
    process::Process,
    profile_command::ProfileCommand,
    status_format::StatusFormat,
};

pub async fn run() -> Result<()> {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    let Some(cli) = Cli::parse_or_help() else {
        return Ok(());
    };
    let Some(mut command) = cli.command else {
        Cli::command().print_help()?;
        return Ok(());
    };
    if let Command::Portal(options) = command {
        ensure!(
            !cli.workspace.example
                && cli.workspace.profile.is_none()
                && cli.workspace.vars.is_empty(),
            "workspace flags cannot be used with portal"
        );
        return crate::portal::run(options, cli.workspace.config, cli.json).await;
    }
    let mode = if let Command::Ui {
        action, foreground, ..
    } = &mut command
    {
        let mode = super::mode::Mode::resolve(matches!(action, Dashboard::Daemon(_)), *foreground)?;
        *action = (*action).into_action();
        mode
    } else {
        super::mode::Mode::Automatic
    };
    let daemon = mode == super::mode::Mode::Daemon;
    let format = match &command {
        Command::Status {
            format: Some(value),
        } => *value,
        _ if cli.json => StatusFormat::Json,
        _ => StatusFormat::Std,
    };
    ensure!(
        !cli.json
            || matches!(
                command,
                Command::Status { .. }
                    | Command::Server(_)
                    | Command::Profile(_)
                    | Command::Binding(_)
                    | Command::Ui {
                        action: Dashboard::Process(Process::Status),
                        ..
                    }
            ),
        "--json requires status, profile, binding, server or ui status"
    );
    if let Command::Init { global: true, .. } = command {
        ensure!(
            cli.workspace.config.is_none() && !cli.workspace.example,
            "--global cannot be combined with -c/--config or --example"
        );
    }
    let explicit_config = cli.workspace.config.is_some();
    let path = if cli.workspace.example {
        PathBuf::from(EXAMPLE)
    } else if let Some(path) = cli.workspace.config {
        path
    } else if let Command::Init {
        global,
        schema,
        auto_complete,
    } = command
    {
        let (path, created) = config::init_workspace(global, schema && auto_complete.is_none())?;
        if created {
            println!("Created {}", path.display());
            if let Some(ide) = auto_complete {
                ide.install(&path)?;
            }
            return Ok(());
        }
        path
    } else {
        config::discover()?
    };
    // Sync runs before workspace validation because includes may not exist yet.
    if let Command::Init {
        auto_complete: Some(ide),
        ..
    } = command
    {
        ensure!(!cli.workspace.example, "preview is read-only");
        return ide.install(&path);
    }
    if let Command::Config(ConfigCommand::Sync { watch }) = command {
        ensure!(!cli.workspace.example, "preview is read-only");
        if watch {
            return super::include_watch::Inputs::watch(&path);
        }
        return super::include_sync::Graph::sync(&path);
    }
    if let Command::Ui { action, .. } = &command {
        match action {
            Dashboard::Daemon(setting) => {
                return super::background::Background::new(&serve::socket(&path)?, true)
                    .configure(*setting);
            }
            Dashboard::Pair => return serve::pair(&path).await,
            Dashboard::Cancel => return serve::cancel(&path).await,
            Dashboard::Process(Process::Stop) => return serve::stop(&path, daemon).await,
            Dashboard::Process(Process::Status) => {
                return serve::status(&path, cli.json, daemon).await;
            }
            Dashboard::Process(_) => {}
            _ => unreachable!(),
        }
    }
    if matches!(command, Command::Config(ConfigCommand::Check))
        && !cli.workspace.example
        && let Some(version) = config::editor_schema_mismatch(&path)
    {
        let update = if explicit_config {
            format!(
                "ws -c {} init --schema",
                infrastructure::ssh::quote(&path.to_string_lossy())
            )
        } else if path.is_absolute() {
            "ws init --global --schema".to_owned()
        } else {
            "ws init --schema".to_owned()
        };
        eprintln!(
            "Warning: editor schema v{version} differs from ws v{}. Run {update} to update the link.",
            env!("CARGO_PKG_VERSION")
        );
    }
    let selected = match &command {
        Command::Profile(ProfileCommand::Use { name }) => Some(name.clone()),
        Command::Profile(ProfileCommand::Reset) => Some(String::new()),
        Command::Profile(ProfileCommand::Switch { .. }) => {
            ensure!(
                cli.workspace.profile.is_none(),
                "profile switch uses the saved profile, omit -p"
            );
            None
        }
        Command::Config(ConfigCommand::Check | ConfigCommand::Render { .. }) => {
            Some(cli.workspace.profile.clone().unwrap_or_default())
        }
        _ => cli.workspace.profile.clone(),
    };
    let mut station = ApplicationState::load(
        &path,
        selected,
        cli.workspace.mode,
        cli.workspace.vars.into_iter().collect(),
    )?;
    let profile = station.profile.clone();
    let mut binding = None;
    let mut task = None;
    let (op, names) = match command {
        Command::Server(action) => {
            return super::admin::administer(&station, &path, action.into(), cli.json).await;
        }
        Command::Config(ConfigCommand::Render { format }) => return format.print(&station.config),
        Command::Config(ConfigCommand::Check) => {
            let doc = &station.config;
            let ws = Workspace::resolve(doc, &profile, station.mode)?;
            for (id, _) in fields(&doc["profiles"]) {
                Workspace::resolve(doc, id, workspaces::RunMode::Development)?;
            }
            println!(
                "{}  {}  -  {} resources  -  {} profiles",
                paint("OK Valid", "1;32"),
                if station.preview {
                    "config/config.example.yaml".into()
                } else {
                    path.display().to_string()
                },
                ws.resources.len(),
                fields(&doc["profiles"]).count()
            );
            return Ok(());
        }
        Command::Ui {
            port,
            action,
            no_key,
            ..
        } => {
            return serve::start(
                &path,
                station,
                port,
                mode,
                no_key,
                matches!(action, Dashboard::Process(Process::Restart)),
                cli.workspace.profile.as_deref(),
            )
            .await;
        }
        Command::Portal(_) | Command::Config(ConfigCommand::Sync { .. }) => unreachable!(),
        Command::Status { .. } => (Op::Observe, vec![]),
        Command::Profile(action) => {
            return super::selections::profile(&mut station, action, cli.json);
        }
        Command::Binding(BindingCommand::List) => {
            return super::selections::bindings(&station, None, cli.json);
        }
        Command::Binding(BindingCommand::Show { resource }) => {
            return super::selections::bindings(&station, Some(&resource), cli.json);
        }
        Command::Binding(BindingCommand::Reset { resource }) => {
            binding = Some(Binding::default());
            (Op::Bind, vec![resource])
        }
        Command::Binding(BindingCommand::Set {
            resource,
            scope,
            control,
        }) => {
            binding = Some(Binding { scope, control });
            (Op::Bind, vec![resource])
        }
        Command::Up { resources, no_deps } => {
            (if no_deps { Op::UpOnly } else { Op::Up }, resources)
        }
        Command::Stop { resources } => (Op::Stop, resources),
        Command::Restart { resources, no_deps } => (
            if no_deps {
                Op::RestartOnly
            } else {
                Op::Restart
            },
            resources,
        ),
        Command::Down => (Op::Down, vec![]),
        Command::Logs {
            resource,
            tail,
            follow,
            no_follow,
        } => {
            let stream = !no_follow && (follow || tail.is_some());
            return crate::cases::workspaces::logs(
                &station,
                resource.as_deref(),
                tail.unwrap_or(50),
                stream,
            );
        }
        Command::Action { resource, task: id } => {
            task = Some(id);
            (Op::Action, vec![resource])
        }
        Command::Init { schema, .. } => {
            return super::initialize::initialize(&station, &path, schema);
        }
    };
    let mut data = execute(
        &mut station,
        &profile,
        op,
        &names,
        task.as_deref(),
        binding,
        0,
    )?;
    if let Some(object) = data.as_object_mut() {
        object.remove("summary");
    }
    if let Some(rows) = data.get_mut("services").and_then(|v| v.as_array_mut()) {
        for row in rows {
            if let Some(object) = row.as_object_mut() {
                object.remove("diagnostic");
            }
        }
    }
    display(&data, op, format)
}
