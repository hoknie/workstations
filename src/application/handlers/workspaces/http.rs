use crate::handlers::App;
use crate::handlers::{request::workspace::Input, response::workspace::error};
use anyhow::Result;
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::Value;
use workspaces::Diagnostic;
use workspaces::DiagnosticCode;
use workspaces::{Operation as Op, PeerCapability};

use super::{dispatch, read};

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
        Ok(Err(e)) if Diagnostic::from_error(&e).code == DiagnosticCode::access_denied => {
            error(StatusCode::FORBIDDEN, Diagnostic::access_denied())
        }
        Ok(Err(e)) if Diagnostic::from_error(&e).code == DiagnosticCode::resource_in_use => {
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
    headers: axum::http::HeaderMap,
) -> Response {
    // Only clients explicitly negotiating the extension with a resource grant
    // can see the active profile. Keep ordinary/legacy snapshots unchanged.
    let negotiated = !grants.is_empty()
        && headers
            .get("x-workstation-portal")
            .is_some_and(|v| v == "1");
    let profile = if negotiated {
        Some(app.station.lock().await.profile.clone())
    } else {
        None
    };
    let states = headers
        .get("x-workstation-states")
        .is_some_and(|v| v == "1");
    let mut result = if states {
        background_states(&app, profile.as_deref()).await
    } else {
        read(
            &app,
            Input {
                action: if headers
                    .get("x-workstation-layout")
                    .is_some_and(|v| v == "1")
                {
                    Op::InspectLayout
                } else {
                    Op::Inspect
                },
                names: vec![],
                force: false,
                no_deps: false,
                profile: profile.clone(),
                next_profile: None,
                task: None,
                token_name: None,
                grants: None,
                ttl_seconds: None,
                log_offset: 0,
                binding: None,
            },
        )
        .await
    };
    if let (Ok(data), Some(profile)) = (&mut result, profile) {
        data["portal"] = serde_json::json!({
            "protocol":1, "version":env!("CARGO_PKG_VERSION"), "profile":profile,
            "capabilities":[PeerCapability::Status,PeerCapability::Resource,PeerCapability::ExpectedProfile]
        });
    }
    if let Ok(data) = &mut result
        && let Some(rows) = data["services"].as_array_mut()
    {
        for row in rows {
            let permitted = grants.get(workspaces::text(&row["name"]));
            if let Some(allowed) = row["allowed"].as_array_mut() {
                for op in allowed.iter_mut() {
                    if op == Op::Up.as_ref() {
                        *op = serde_json::json!(Op::Start);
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
    body: Result<Json<Input<String>>, axum::extract::rejection::JsonRejection>,
) -> Response {
    match body {
        Ok(Json(input)) => match input.parse() {
            Ok(command) => respond(dispatch(app, command, None).await),
            Err(diagnostic) => error(StatusCode::BAD_REQUEST, diagnostic),
        },
        Err(rejection) => error(rejection.status(), Diagnostic::invalid_request()),
    }
}

fn respond(result: Result<Value>) -> Response {
    match result {
        Ok(data) => Json(data).into_response(),
        Err(e) => {
            let diagnostic = Diagnostic::from_error(&e);
            let status = match diagnostic.code {
                DiagnosticCode::workstation_busy | DiagnosticCode::workspace_locked => {
                    StatusCode::CONFLICT
                }
                _ => StatusCode::BAD_REQUEST,
            };
            error(status, diagnostic)
        }
    }
}

// Return the first state snapshot. The blocking task finishes health probes
// into the per-workspace cache, without retaining an HTTP connection.
async fn background_states(app: &App, profile: Option<&str>) -> Result<Value> {
    use crate::cases::workspaces::{Access, WorkspaceCommand, execute_locked};
    let mut station = app.station.lock().await.clone();
    let profile = profile.unwrap_or(&station.profile).to_owned();
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    tokio::task::spawn_blocking(move || {
        let result = execute_locked(
            &mut station,
            WorkspaceCommand {
                profile: &profile,
                operation: Op::Inspect,
                names: &[],
                task: None,
                log_offset: 0,
            },
            Access::Watch {
                partial: &|data| {
                    let _ = tx.try_send(Ok(data));
                },
                permitted: None,
            },
        );
        let _ = tx.try_send(result);
    });
    rx.recv()
        .await
        .ok_or_else(|| Diagnostic::peer_unavailable())?
}
