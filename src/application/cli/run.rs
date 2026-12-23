use super::serve;

use crate::cases::workspaces::execute;
use anyhow::{Result, ensure};
use clap::{
    Parser, Subcommand,
    builder::styling::{AnsiColor, Styles},
};
use infrastructure::providers::application_state::{ApplicationState, EXAMPLE};
use serde_json::Value;
use std::{
    io::{self, IsTerminal},
    path::PathBuf,
};
use unicode_width::UnicodeWidthStr;
use workspaces::{Workspace, dto::selection::Binding, fields, text};

const STYLE: Styles = Styles::styled()
    .header(AnsiColor::Cyan.on_default().bold())
    .usage(AnsiColor::Cyan.on_default().bold())
    .literal(AnsiColor::Green.on_default().bold())
    .placeholder(AnsiColor::Yellow.on_default());

#[derive(Parser)]
#[command(name="ws",version,styles=STYLE,about="Workstation  -  Services and infrastructure",after_help="Examples\n  ws init\n  ws init --global\n  ws --example ui\n  ws check -c config/config.yaml\n  ws up api\n  ws logs i:db")]
struct Cli {
    /// Workspace YAML file (default: ./workspace.yaml, then ~/.config/workstation/workspace.yaml)
    #[arg(short, long, global = true, conflicts_with = "example")]
    config: Option<PathBuf>,
    /// Explore the sample without running commands or probes
    #[arg(long, global = true)]
    example: bool,
    /// Override the saved profile or YAML default_profile
    #[arg(short, long, global = true)]
    profile: Option<String>,
    /// Restrict controls by runtime mode
    #[arg(long,global=true,default_value="development",value_parser=["development","production"])]
    mode: String,
    /// Override a variable (repeatable)
    #[arg(long="set",global=true,value_name="KEY=VALUE",value_parser=parse_var)]
    vars: Vec<(String, String)>,
    /// Print a JSON snapshot
    #[arg(long, global = true)]
    json: bool,
    /// Override ui.port (default 7310, 0 selects a free port)
    #[arg(long, global = true)]
    port: Option<u16>,
    #[command(subcommand)]
    command: Option<Command>,
}
fn parse_var(s: &str) -> Result<(String, String), String> {
    let (k, v) = s.split_once('=').ok_or("expected KEY=VALUE")?;
    if k.is_empty()
        || k.starts_with(|c: char| c.is_ascii_digit())
        || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("invalid variable name".into());
    }
    Ok((k.into(), v.into()))
}
#[derive(Subcommand)]
enum Dashboard {
    /// Reload the dashboard and print its URL, leaving services running
    Restart,
    /// Cancel the current dashboard operation immediately
    Cancel,
    /// Stop only the dashboard for this workspace
    Stop,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum StatusFormat {
    Std,
    Json,
    Yaml,
}

#[derive(Subcommand)]
enum Command {
    /// Manage server mode and tokens. Generate rotates a key, update replaces its grants.
    Admin {
        #[arg(default_value = "status", value_parser = ["status", "enable", "disable", "generate", "revoke", "reset","update"])]
        task: String,
        /// Named token. Omit for the legacy status-only key.
        #[arg(long)]
        name: Option<String>,
        /// Repeat for each resource, e.g. --grant i:db=logs,restart
        #[arg(long = "grant", requires = "name", value_name = "ID=ACTION,...")]
        grants: Vec<String>,
        /// Expire a generated token after 1 to 31536000 seconds (default: never)
        #[arg(long)]
        ttl_seconds: Option<u64>,
        /// Explicitly remove all resource grants from a named token
        #[arg(long, requires = "name", conflicts_with = "grants")]
        status_only: bool,
    },
    /// Inspect resources, health and ports
    #[command(visible_alias = "ps")]
    Status {
        /// Output format (default: std)
        #[arg(long, value_enum, conflicts_with = "json")]
        format: Option<StatusFormat>,
    },
    /// Validate YAML, references and dependencies and check the editor schema version
    Check,
    /// Start the local dashboard in the background or print its URL
    Ui {
        /// Keep the server attached to the current terminal
        #[arg(long, global = true)]
        foreground: bool,
        /// Allow any local user to open the dashboard without a private link
        #[arg(long, global = true)]
        no_key: bool,
        #[command(subcommand)]
        action: Option<Dashboard>,
    },
    /// Start resources in dependency order
    Up { resources: Vec<String> },
    /// Stop selected resources
    Stop { resources: Vec<String> },
    /// Stop and start selected resources
    Restart { resources: Vec<String> },
    /// Stop the managed stack
    Down,
    /// Show recent output
    Logs { resource: String },
    /// Run a named YAML action
    Action { resource: String, task: String },
    /// Select and remember a profile (omit the ID to restore the YAML default)
    Profile { id: Option<String> },
    /// Override scope or control for this profile (omit both to reset)
    Bind {
        resource: String,
        #[arg(long)]
        scope: Option<String>,
        #[arg(long)]
        control: Option<String>,
    },
    /// Create workspace.yaml if missing and initialize configured environment values
    Init {
        /// Target ~/.config/workstation/workspace.yaml instead of ./workspace.yaml
        #[arg(long)]
        global: bool,
        /// Add or update the editor schema link for this version without initializing .env
        #[arg(long)]
        schema: bool,
    },
}

fn paint(s: &str, color: &str) -> String {
    if io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
        format!("\x1b[{color}m{s}\x1b[0m")
    } else {
        s.into()
    }
}

fn render(data: &Value) {
    let header = ["RESOURCE", "STATE", "HEALTH", "PORTS"];
    let mut widths = header.map(UnicodeWidthStr::width);
    let rows = workspaces::items(&data["services"])
        .map(|r| {
            let cells = [
                {
                    let name = text(&r["name"]);
                    if r["kind"] == "docker" {
                        name.strip_prefix("i:").unwrap_or(name)
                    } else {
                        name
                    }
                    .to_owned()
                },
                text(&r["state"]).to_owned(),
                text(&r["health"]).to_owned(),
                workspaces::strings(&r["ports"])
                    .collect::<Vec<_>>()
                    .join(", "),
            ];
            for (width, cell) in widths.iter_mut().zip(&cells) {
                *width = (*width).max(cell.width());
            }
            (r, cells)
        })
        .collect::<Vec<_>>();
    // Measure before applying terminal colors. Both sections share the same columns.
    let columns = |cells: [&str; 4], color: Option<&str>| {
        let mut line = String::new();
        for (index, cell) in cells.into_iter().enumerate() {
            if index == 1
                && let Some(color) = color
            {
                line.push_str(&paint(cell, color));
            } else {
                line.push_str(cell);
            }
            line.extend(std::iter::repeat_n(' ', widths[index] - cell.width() + 2));
        }
        line
    };
    println!(
        "{}  /  {}  {}",
        paint(
            data["workspace"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("Workstation"),
            "1;36"
        ),
        text(&data["target"]),
        text(&data["profile"])
    );
    for (kind, title) in [("app", "Services"), ("docker", "Infrastructure")] {
        let rows = rows
            .iter()
            .filter(|(r, _)| r["kind"] == kind)
            .collect::<Vec<_>>();
        if rows.is_empty() {
            continue;
        }
        println!(
            "\n{}   {}/{} running",
            paint(title, "1"),
            rows.iter().filter(|(r, _)| r["state"] == "running").count(),
            rows.len()
        );
        println!(
            "{}",
            paint(&format!("  {}SCOPE / CONTROL", columns(header, None)), "2")
        );
        for (r, cells) in rows {
            let state = text(&r["state"]);
            let color = if r["health"] == "unhealthy" || state == "unknown" {
                "31"
            } else if state == "running" {
                "32"
            } else {
                "90"
            };
            let detail = if r["scope"].is_string() {
                let mut label = format!("{} / {}", text(&r["scope"]), text(&r["control"]));
                if r["ssh"] == true {
                    label.push_str(" via SSH");
                    if let Some(id) = r["connection"].as_str() {
                        label.push_str(&format!(" ({id})"));
                    }
                }
                let services = workspaces::strings(&r["compose_services"])
                    .collect::<Vec<_>>()
                    .join(", ");
                if !services.is_empty() {
                    label.push_str(&format!(" [{services}]"));
                }
                if r["readonly"] == true {
                    label.push_str(" - read only");
                }
                label
            } else {
                text(&r["detail"]).into()
            };
            println!(
                "{} {}{detail}",
                paint("*", color),
                columns(cells.each_ref().map(String::as_str), Some(color))
            );
            if state == "unknown" {
                eprintln!("  {}", text(&r["detail"]))
            }
        }
    }
}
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
            cli.config.is_none() && !cli.example,
            "--global cannot be combined with -c/--config or --example"
        );
    }
    let explicit_config = cli.config.is_some();
    let path = if cli.example {
        PathBuf::from(EXAMPLE)
    } else if let Some(path) = cli.config {
        path
    } else if let Command::Init { global, schema } = command {
        let (path, created) = config::init_workspace(global, schema)?;
        if created {
            println!("Created {}", path.display());
            return Ok(());
        }
        path
    } else {
        config::discover()?
    };
    if let Command::Ui { action, .. } = &command {
        match action {
            Some(Dashboard::Cancel) => return serve::cancel(&path).await,
            Some(Dashboard::Stop) => return serve::stop(&path).await,
            Some(Dashboard::Restart) | None => {}
        }
    }
    if matches!(command, Command::Check)
        && !cli.example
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
        Command::Check => Some(cli.profile.clone().unwrap_or_default()),
        _ => cli.profile.clone(),
    };
    let mut station =
        ApplicationState::load(&path, selected, cli.mode, cli.vars.into_iter().collect())?;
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
            let mut permissions = infrastructure::storage::server::Grants::new();
            for grant in grants {
                let (resource, actions) = grant
                    .split_once('=')
                    .ok_or_else(|| anyhow::anyhow!("expected ID=ACTION,..."))?;
                permissions
                    .entry(resource.into())
                    .or_default()
                    .extend(actions.split(',').map(str::to_owned));
            }
            let status = crate::cases::servers::admin(
                &station,
                &task,
                name.as_deref(),
                (status_only || !permissions.is_empty()).then_some(permissions),
                ttl_seconds,
            )?;
            if cli.json {
                println!("{status}");
            } else if let Some(key) = status["token"].as_str() {
                println!("{key}");
            } else {
                let mode = if status["enabled"] == true {
                    paint("enabled", "32")
                } else {
                    paint("disabled", "33")
                };
                let token = if status["external"] == true {
                    "WS_PEER_KEY"
                } else if status["expired"] == true {
                    "expired"
                } else if status["has_token"] == true {
                    "configured"
                } else {
                    "missing"
                };
                println!("Server API - {mode}  /  Status-only key - {token}");
                if let Some(url) = status["url"].as_str() {
                    println!("Endpoint     - {url}");
                }
                for (name, entry) in workspaces::fields(&status["tokens"]) {
                    let state = if entry["expired"] == true {
                        "expired"
                    } else if entry["active"] == true {
                        "issued"
                    } else {
                        "inactive"
                    };
                    println!("  {name} ({state}) {}", entry["grants"]);
                    if let Some(end) = entry["expires_at"].as_u64() {
                        println!("    Expires (Unix seconds) - {end}");
                    }
                }
            }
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
                cli.profile.as_deref(),
            )
            .await;
        }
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
        Command::Logs { resource } => ("logs", vec![resource]),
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
            let path =
                infrastructure::environment::initialize(&station.root, &station.config["env"])?;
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
fn display(data: &Value, op: &str, format: StatusFormat) -> Result<()> {
    if matches!(format, StatusFormat::Yaml) {
        print!("{}", yaml_serde::to_string(data)?);
    } else if matches!(format, StatusFormat::Json) {
        println!("{data}")
    } else if matches!(op, "observe" | "bind") {
        render(data)
    } else if let Some(output) = data["output"].as_str().filter(|s| !s.is_empty()) {
        println!("{output}")
    }
    ensure!(data["error"].is_null(), "{}", text(&data["error"]));
    ensure!(
        !workspaces::items(&data["services"]).any(|r| r["state"] == "unknown"),
        "some resources could not be inspected"
    );
    Ok(())
}
