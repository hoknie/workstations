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
    path::{Path, PathBuf},
};
use workspaces::{Workspace, dto::selection::Binding, fields, text};

const STYLE: Styles = Styles::styled()
    .header(AnsiColor::Cyan.on_default().bold())
    .usage(AnsiColor::Cyan.on_default().bold())
    .literal(AnsiColor::Green.on_default().bold())
    .placeholder(AnsiColor::Yellow.on_default());

#[derive(Parser)]
#[command(name="ws",version,styles=STYLE,about="Workstation  -  Services and infrastructure",after_help="Examples\n  ws --example ui\n  ws check -c config/config.yaml\n  ws up api\n  ws logs i:db")]
struct Cli {
    /// Workspace YAML file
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
    /// Cancel the current dashboard operation immediately
    Cancel,
    /// Stop only the dashboard for this workspace
    Stop,
}

#[derive(Subcommand)]
enum Command {
    /// Manage read-only snapshots (generate replaces the token, reset restores YAML mode)
    Admin {
        #[arg(default_value = "status", value_parser = ["status", "enable", "disable", "generate", "revoke", "reset"])]
        task: String,
    },
    /// Inspect resources, health and ports
    #[command(visible_alias = "ps")]
    Status,
    /// Validate YAML, schema, references and dependencies
    Check,
    /// Start the local dashboard in the background or print its URL
    Ui {
        /// Keep the server attached to the current terminal
        #[arg(long)]
        foreground: bool,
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
    /// Create missing environment values from the workspace template
    Init,
}

fn paint(s: &str, color: &str) -> String {
    if io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
        format!("\x1b[{color}m{s}\x1b[0m")
    } else {
        s.into()
    }
}
fn render(data: &Value) {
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
        let rows = workspaces::items(&data["services"])
            .filter(|r| r["kind"] == kind)
            .collect::<Vec<_>>();
        if rows.is_empty() {
            continue;
        }
        println!(
            "\n{}   {}/{} running",
            paint(title, "1"),
            rows.iter().filter(|r| r["state"] == "running").count(),
            rows.len()
        );
        println!(
            "{}",
            paint(
                "  RESOURCE             STATE         HEALTH       PORTS             SCOPE / CONTROL",
                "2"
            )
        );
        for r in rows {
            let state = text(&r["state"]);
            let color = if r["health"] == "unhealthy" || state == "unknown" {
                "31"
            } else if state == "running" {
                "32"
            } else {
                "90"
            };
            let ports = workspaces::strings(&r["ports"])
                .collect::<Vec<_>>()
                .join(", ");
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
                "{} {:20} {} {:12} {ports:17} {detail}",
                paint("*", color),
                text(&r["name"]),
                paint(&format!("{state:13}"), color),
                text(&r["health"])
            );
            if state == "unknown" {
                eprintln!("  {}", text(&r["detail"]))
            }
        }
    }
}
pub async fn run() -> Result<()> {
    let cli = Cli::parse();
    let command = cli.command.unwrap_or(Command::Status);
    ensure!(
        !cli.json
            || matches!(
                command,
                Command::Status | Command::Bind { .. } | Command::Admin { .. }
            ),
        "--json requires status, bind or admin"
    );
    let path = if cli.example {
        PathBuf::from(EXAMPLE)
    } else {
        cli.config.unwrap_or_else(|| {
            [
                "workspace.yaml",
                "config/config.yaml",
                "config/workspace.yaml",
            ]
            .into_iter()
            .find(|p| Path::new(p).exists())
            .unwrap_or(EXAMPLE)
            .into()
        })
    };
    if let Command::Ui {
        action: Some(action),
        ..
    } = command
    {
        return match action {
            Dashboard::Cancel => serve::cancel(&path).await,
            Dashboard::Stop => serve::stop(&path).await,
        };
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
        Command::Admin { task } => {
            let status = crate::cases::servers::admin(&station, &task)?;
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
                } else if status["has_token"] == true {
                    "configured"
                } else {
                    "missing"
                };
                println!("Snapshot API - {mode}  /  Token - {token}");
                if let Some(url) = status["url"].as_str() {
                    println!("Endpoint     - {url}");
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
        Command::Ui { foreground, .. } => {
            return serve::start(&path, station, cli.port, foreground, cli.profile.as_deref())
                .await;
        }
        Command::Status => ("observe", vec![]),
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
        Command::Init => {
            ensure!(!station.preview, "preview is read-only");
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
    display(&data, op, cli.json)
}
fn display(data: &Value, op: &str, json: bool) -> Result<()> {
    if json {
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
