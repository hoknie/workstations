use super::{output::display, profile_command::ProfileCommand, status_format::StatusFormat};
use crate::cases::workspaces::WorkspaceCommand;
use anyhow::Result;
use infrastructure::providers::application_state::ApplicationState;
use serde_json::json;
use workspaces::Operation as Op;
use workspaces::{fields, text};

pub(super) fn profile(
    station: &mut ApplicationState,
    command: ProfileCommand,
    json: bool,
) -> Result<()> {
    let current = station.profile.clone();
    let label = if current.is_empty() {
        "(base)"
    } else {
        &current
    };
    match command {
        ProfileCommand::Current => {
            if json {
                println!("{}", json!({"profile":current}));
            } else {
                println!("{label}");
            }
        }
        ProfileCommand::List => {
            let names = fields(&station.config["profiles"])
                .map(|(name, _)| name)
                .collect::<Vec<_>>();
            if json {
                println!(
                    "{}",
                    json!({"profile":current,"profiles":names,"default_profile":station.config["default_profile"]})
                );
            } else {
                if current.is_empty() {
                    println!("* {label}");
                }
                for name in names {
                    let mark = if name == &current { "*" } else { " " };
                    let suffix = if name == text(&station.config["default_profile"]) {
                        " (default)"
                    } else {
                        ""
                    };
                    println!("{mark} {name}{suffix}");
                }
            }
        }
        action => {
            let result = match action {
                ProfileCommand::Switch { name } => {
                    crate::cases::workspaces::switch_profile(station, &current, &name)?
                }
                ProfileCommand::Use { .. } | ProfileCommand::Reset => {
                    crate::cases::workspaces::execute(
                        station,
                        WorkspaceCommand {
                            profile: &current,
                            operation: Op::Profile,
                            names: &[],
                            task: None,
                            log_offset: 0,
                        },
                        None,
                    )?
                }
                _ => unreachable!(),
            };
            if json {
                println!("{}", json!({"profile":station.profile}));
            } else {
                display(&result, Op::Profile, StatusFormat::Std)?;
            }
        }
    }
    Ok(())
}

pub(super) fn bindings(
    station: &ApplicationState,
    resource: Option<&str>,
    json: bool,
) -> Result<()> {
    let data = crate::cases::workspaces::bindings(station, resource)?;
    if json {
        println!("{data}");
    } else {
        let rows = workspaces::items(&data["resources"]);
        if data["resources"] == json!([]) {
            println!("No manual bindings");
        }
        for row in rows {
            let manual = &row["binding"];
            println!(
                "{}  scope={}  control={}  override={}",
                text(&row["name"]),
                text(&row["scope"]),
                text(&row["control"]),
                if manual.is_null() {
                    "none".to_owned()
                } else {
                    manual.to_string()
                }
            );
        }
    }
    Ok(())
}
