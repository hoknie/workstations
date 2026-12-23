use super::{request::workspace::Input, response::workspace::error};
use crate::kernel::router::App;
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use infrastructure::{progress, providers::application_state::ApplicationState};
use serde_json::Value;
use workspaces::Diagnostic;

pub(crate) async fn resource(
    State(app): State<App>,
    headers: axum::http::HeaderMap,
    Json(request): Json<crate::cases::workspaces::ResourceRequest>,
) -> Response {
    let token = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default()
        .to_owned();
    let mut station = app.station.lock().await.clone();
    let result = tokio::task::spawn_blocking(move || {
        crate::cases::workspaces::peer_operation(&mut station, &token, request)
    })
    .await;
    match result {
        Ok(Ok(data)) => Json(data).into_response(),
        Ok(Err(e)) if Diagnostic::from_error(&e).code == "access_denied" => {
            error(StatusCode::FORBIDDEN, Diagnostic::access_denied())
        }
        Ok(Err(e)) if Diagnostic::from_error(&e).code == "resource_in_use" => {
            let detail = Diagnostic::from_error(&e);
            error(
                StatusCode::CONFLICT,
                Diagnostic::resource_in_use(workspaces::text(&detail.params["consumer"])),
            )
        }
        _ => error(StatusCode::CONFLICT, Diagnostic::execution_failed()),
    }
}

pub(crate) async fn snapshot(
    State(app): State<App>,
    axum::Extension(grants): axum::Extension<infrastructure::storage::server::Grants>,
) -> Response {
    let mut result = read(
        &app,
        Input {
            action: "inspect".into(),
            names: vec![],
            profile: None,
            next_profile: None,
            task: None,
            token_name: None,
            grants: None,
            ttl_seconds: None,
            log_offset: 0,
            binding: None,
        },
    )
    .await;
    if let Ok(data) = &mut result
        && let Some(rows) = data["services"].as_array_mut()
    {
        for row in rows {
            let permitted = grants.get(workspaces::text(&row["name"]));
            if let Some(allowed) = row["allowed"].as_array_mut() {
                for op in allowed.iter_mut() {
                    if op == "up" {
                        *op = serde_json::json!("start");
                    }
                }
                allowed.retain(|op| permitted.is_some_and(|g| g.contains(workspaces::text(op))));
            }
        }
    }
    respond(result)
}

pub(crate) async fn execute(
    State(app): State<App>,
    body: Result<Json<Input>, axum::extract::rejection::JsonRejection>,
) -> Response {
    match body {
        Ok(Json(input)) => respond(dispatch(app, input, None).await),
        Err(rejection) => error(rejection.status(), Diagnostic::invalid_request()),
    }
}

fn respond(result: Result<Value>) -> Response {
    match result {
        Ok(data) => Json(data).into_response(),
        Err(e) => {
            let diagnostic = Diagnostic::from_error(&e);
            let status = match diagnostic.code {
                "workstation_busy" | "workspace_locked" => StatusCode::CONFLICT,
                _ => StatusCode::BAD_REQUEST,
            };
            error(status, diagnostic)
        }
    }
}

fn run(station: &mut ApplicationState, input: Input) -> Result<Value> {
    let profile = match input.profile {
        Some(id) if id.is_empty() => {
            workspaces::text(&station.config["default_profile"]).to_owned()
        }
        Some(id) => id,
        None => station.profile.clone(),
    };
    let mut data = if input.action == "switch" {
        let next = input
            .next_profile
            .context(Diagnostic::missing_destination())?;
        ensure!(
            !next.is_empty() || station.config["default_profile"].is_null(),
            Diagnostic::invalid_destination()
        );
        crate::cases::workspaces::switch_profile(station, &profile, &next)?
    } else {
        crate::cases::workspaces::execute(
            station,
            &profile,
            &input.action,
            &input.names,
            input.task.as_deref(),
            input.binding,
            input.log_offset,
        )?
    };
    if let Some(rows) = data.get_mut("services").and_then(|v| v.as_array_mut()) {
        for row in rows {
            if let Some(object) = row.as_object_mut()
                && let Some(detail) = object.remove("diagnostic")
            {
                object.insert("detail".into(), detail);
            }
        }
    }
    if let Some(summary) = data.get_mut("summary").and_then(|v| v.as_array_mut()) {
        // Bound command output in summaries.
        let mut remaining = 24000usize;
        for entry in summary.iter_mut().rev() {
            if let Some(raw) = entry["output"].as_str() {
                let start = raw
                    .char_indices()
                    .rev()
                    .nth(remaining)
                    .map_or(0, |(i, c)| i + c.len_utf8());
                remaining = remaining.saturating_sub(raw[start..].chars().count());
                entry["output"] = Value::String(raw[start..].into());
            }
        }
        data.as_object_mut().unwrap().remove("output");
    }
    if input.action != "logs"
        && let Some(s) = data["output"].as_str()
    {
        let start = s.char_indices().rev().nth(23999).map_or(0, |(i, _)| i);
        data["output"] = Value::String(s[start..].into());
    }
    Ok(data)
}

// Readers take a snapshot of the configuration. Never wait for a build or a
// process health check while holding the application's state mutex.
pub(super) async fn read(app: &App, mut input: Input) -> Result<Value> {
    let mut station = app.station.lock().await.clone();
    if input.action == "status" {
        input.action = "observe".into();
    }
    ensure!(
        matches!(
            input.action.as_str(),
            "observe" | "logs" | "inspect" | "placement" | "variables"
        ),
        Diagnostic::unsupported_read()
    );
    tokio::task::spawn_blocking(move || run(&mut station, input)).await?
}

pub(super) async fn dispatch(app: App, input: Input, request_id: Option<&str>) -> Result<Value> {
    ensure!(
        input.log_offset == 0 || input.action == "logs",
        Diagnostic::invalid_request()
    );
    let switching = input.action == "switch";
    ensure!(
        switching == input.next_profile.is_some(),
        Diagnostic::invalid_destination()
    );
    match input.action.as_str() {
        "switch" => ensure!(
            input.profile.is_some()
                && input.names.is_empty()
                && input.binding.is_none()
                && input.task.is_none(),
            Diagnostic::invalid_switch()
        ),
        "admin" => {
            ensure!(
                input.names.is_empty() && input.binding.is_none() && input.profile.is_none(),
                Diagnostic::invalid_admin_request()
            );
            let task = input.task.context(Diagnostic::missing_admin_task())?;
            let station = app.station.lock().await.clone();
            let live = app.live.clone();
            let mut result = tokio::task::spawn_blocking(move || {
                let mut status = crate::cases::servers::admin(
                    &station,
                    &task,
                    input.token_name.as_deref(),
                    input.grants,
                    input.ttl_seconds,
                )?;
                if task != "status" {
                    // Notify even if the requesting socket closes before reconciliation.
                    let revision = matches!(task.as_str(), "generate" | "revoke")
                        .then(|| uuid::Uuid::new_v4().to_string());
                    if task == "generate" {
                        status["token_revision"] = serde_json::json!(revision);
                    }
                    live.admin_changed(revision.as_deref());
                }
                Ok::<_, anyhow::Error>(status)
            })
            .await??;
            if let Err(error) = crate::kernel::publication::reconcile(&app).await {
                result["listen_error"] = serde_json::json!(Diagnostic::from_error(&error));
            }
            return Ok(result);
        }
        "variables" => {
            ensure!(
                app.host
                    .parse::<std::net::SocketAddr>()
                    .is_ok_and(|addr| addr.ip().is_loopback()),
                Diagnostic::access_denied()
            );
            return read(&app, input).await;
        }
        "logs" | "placement" => return read(&app, input).await,
        "status" | "bind" => {
            let binding = input.action == "bind";
            let mut station = app.station.lock().await.clone();
            if input.action == "status"
                && (app.live.is_busy()
                    || input.profile.as_ref().is_none_or(|p| *p == station.profile))
            {
                return read(&app, input).await;
            }
            ensure!(!app.live.is_busy(), Diagnostic::workstation_busy());
            let (station, data) = tokio::task::spawn_blocking(move || {
                let data = run(&mut station, input);
                (station, data)
            })
            .await?;
            let data = data?;
            *app.station.lock().await = station;
            if binding {
                app.live.bindings_changed();
            }
            return Ok(data);
        }
        "up" | "stop" | "down" | "restart" | "action" => {}
        _ => anyhow::bail!(Diagnostic::unsupported_operation()),
    }
    let mut station = app.station.lock().await.clone();
    let cancel = app.live.begin(
        &input,
        input.profile.as_deref().unwrap_or(&station.profile),
        request_id,
    )?;
    // The operation owns its lifetime, independent of the initiating tab.
    tokio::spawn(async move {
        let hub = app.live.clone();
        let result = tokio::task::spawn_blocking(move || {
            let result = progress::with(
                cancel,
                move |r, s, m| hub.progress(r, s, m),
                || run(&mut station, input),
            );
            (station.profile, result)
        })
        .await
        .context(Diagnostic::execution_failed());
        let result = match result {
            Ok((profile, result)) => {
                if switching {
                    app.station.lock().await.profile = profile;
                }
                result
            }
            Err(e) => Err(e),
        };
        app.live.finish(&result);
        result
    })
    .await?
}
