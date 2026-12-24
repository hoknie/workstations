use super::serve;

use crate::cases::workspaces::execute;
use anyhow::{Result, ensure};
use clap::Parser;
use infrastructure::providers::application_state::{ApplicationState, EXAMPLE};
use std::path::PathBuf;
use workspaces::{Workspace, dto::selection::Binding, fields};

use super::{
    arguments::Cli,
    command::Command,
    dashboard::Dashboard,
    output::{display, paint},
    status_format::StatusFormat,
};

pub async fn run() -> Result<()> {
    let cli = Cli::parse();
    let command = cli.command.unwrap_or(Command::Status { format: None });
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
                Command::Status { .. } | Command::Bind { .. } | Command::Admin { .. }
            ),
        "--json requires status, bind or admin"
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
    if matches!(command, Command::Sync) {
        ensure!(!cli.workspace.example, "preview is read-only");
        return super::include_sync::Graph::sync(&path);
    }
    if let Command::Ui { action, .. } = &command {
        match action {
            Some(Dashboard::Cancel) => return serve::cancel(&path).await,
            Some(Dashboard::Stop) => return serve::stop(&path).await,
            Some(Dashboard::Restart) | None => {}
        }
    }
    if matches!(command, Command::Check)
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
        Command::Profile { id } => Some(id.clone().unwrap_or_default()),
        Command::Check => Some(cli.workspace.profile.clone().unwrap_or_default()),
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
        Command::Admin {
            task,
            name,
            grants,
            ttl_seconds,
            status_only,
        } => {
            super::admin::administer(
                &station,
                &task,
                name.as_deref(),
                grants,
                ttl_seconds,
                status_only,
                cli.json,
            )?;
            serve::notify_admin(&path, &task).await;
            return Ok(());
        }
        Command::Check => {
            let doc = &station.config;
            let ws = Workspace::resolve(doc, &profile, &station.mode)?;
            for (id, _) in fields(&doc["profiles"]) {
                Workspace::resolve(doc, id, "development")?;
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
            foreground,
            action,
            no_key,
        } => {
            return serve::start(
                &path,
                station,
                cli.port,
                foreground,
                no_key,
                matches!(action, Some(Dashboard::Restart)),
                cli.workspace.profile.as_deref(),
            )
            .await;
        }
        Command::Sync => unreachable!(),
        Command::Status { .. } => ("observe", vec![]),
        Command::Profile { .. } => ("profile", vec![]),
        Command::Bind {
            resource,
            scope,
            control,
        } => {
            binding = Some(Binding { scope, control });
            ("bind", vec![resource])
        }
        Command::Up { resources } => ("up", resources),
        Command::Stop { resources } => ("stop", resources),
        Command::Restart { resources } => ("restart", resources),
        Command::Down => ("down", vec![]),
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
            ("action", vec![resource])
        }
        Command::Init { schema, .. } => {
            ensure!(!station.preview, "preview is read-only");
            if schema {
                let _lock = station.lock()?;
                let status = if config::update_editor_schema(&path)? {
                    "Updated schema"
                } else {
                    "Schema already current"
                };
                println!("{status}: {}", path.display());
                return Ok(());
            }
            if station.config["env"]["template"].is_null() {
                println!("Workspace already exists: {}", path.display());
                return Ok(());
            }
            let _lock = station.lock()?;
            let path = infrastructure::environment::initialize(
                &station.paths.root,
                &station.config["env"],
            )?;
            println!("OK {}", path.display());
            return Ok(());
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
