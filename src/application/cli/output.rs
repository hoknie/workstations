use anyhow::{Result, ensure};
use serde_json::Value;
use std::io::{self, IsTerminal};
use unicode_width::UnicodeWidthStr;
use workspaces::Operation as Op;
use workspaces::text;

use super::status_format::StatusFormat;

pub(super) fn color_enabled() -> bool {
    io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

pub(super) fn paint(s: &str, color: &str) -> String {
    if color_enabled() {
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
                    if r["kind"] == workspaces::DisplayKind::Docker.as_ref() {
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
            rows.iter()
                .filter(|(r, _)| r["state"] == workspaces::ResourceState::Running.as_ref())
                .count(),
            rows.len()
        );
        println!(
            "{}",
            paint(&format!("  {}SCOPE / CONTROL", columns(header, None)), "2")
        );
        for (r, cells) in rows {
            let state = text(&r["state"]);
            let color = if r["health"] == workspaces::Health::Unhealthy.as_ref()
                || state == workspaces::ResourceState::Unknown.as_ref()
            {
                "31"
            } else if state == workspaces::ResourceState::Running.as_ref() {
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
            if state == workspaces::ResourceState::Unknown.as_ref() {
                eprintln!("  {}", text(&r["detail"]))
            }
        }
    }
}

pub(super) fn display(data: &Value, op: Op, format: StatusFormat) -> Result<()> {
    if matches!(format, StatusFormat::Yaml) {
        print!("{}", yaml_serde::to_string(data)?);
    } else if matches!(format, StatusFormat::Json) {
        println!("{data}")
    } else if matches!(op, Op::Observe | Op::Bind) {
        render(data)
    } else if let Some(output) = data["output"].as_str().filter(|s| !s.is_empty()) {
        println!("{output}")
    }
    ensure!(data["error"].is_null(), "{}", text(&data["error"]));
    ensure!(
        !workspaces::items(&data["services"])
            .any(|r| r["state"] == workspaces::ResourceState::Unknown.as_ref()),
        "some resources could not be inspected"
    );
    Ok(())
}

pub(super) fn result(mut data: Value, op: Op, format: StatusFormat) -> Result<()> {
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
