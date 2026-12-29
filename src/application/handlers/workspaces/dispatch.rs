use crate::cases::servers::ServerAction;
use crate::cases::servers::TokenOptions;
use crate::cases::workspaces::WorkspaceCommand;
use crate::handlers::App;
use crate::handlers::request::{PortalTask, workspace::Input};
use anyhow::{Context, Result, ensure};
use infrastructure::{progress, providers::application_state::ApplicationState};
use serde_json::Value;
use workspaces::Diagnostic;
use workspaces::Operation as Op;

fn run(station: &mut ApplicationState, input: Input) -> Result<Value> {
    let profile = match input.profile {
        Some(id) if id.is_empty() => {
            workspaces::text(&station.config["default_profile"]).to_owned()
        }
        Some(id) => id,
        None => station.profile.clone(),
    };
    let data = if input.action == Op::Switch {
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
            WorkspaceCommand {
                profile: &profile,
                operation: WorkspaceCommand::operation(input.action, input.force, input.no_deps)?,
                names: &input.names,
                task: input.task.as_deref(),
                log_offset: input.log_offset,
            },
            input.binding,
        )?
    };
    Ok(super::projection::project(data, input.action))
}

// Readers take a snapshot of the configuration. Never wait for a build or a
// process health check while holding the application's state mutex.
pub(in crate::handlers) async fn read(app: &App, mut input: Input) -> Result<Value> {
    let mut station = app.station.lock().await.clone();
    ensure!(
        !input.force && !input.no_deps,
        Diagnostic::invalid_request()
    );
    if input.action == Op::Status {
        input.action = Op::Observe;
    }
    ensure!(input.action.is_read(), Diagnostic::unsupported_read());
    tokio::task::spawn_blocking(move || run(&mut station, input)).await?
}

pub(in crate::handlers) async fn dispatch(
    app: App,
    input: Input,
    request_id: Option<&str>,
) -> Result<Value> {
    ensure!(
        input.log_offset == 0 || input.action == Op::Logs,
        Diagnostic::invalid_request()
    );
    ensure!(
        !input.force || (input.action == Op::Stop && !input.names.is_empty()),
        Diagnostic::invalid_request()
    );
    ensure!(
        !input.no_deps || (matches!(input.action, Op::Up | Op::Restart) && !input.names.is_empty()),
        Diagnostic::invalid_request()
    );
    let op = input.action;
    let switching = op == Op::Switch;
    ensure!(
        switching == input.next_profile.is_some(),
        Diagnostic::invalid_destination()
    );
    match op {
        Op::Portal => {
            let task = input
                .task
                .as_deref()
                .map(str::parse::<PortalTask>)
                .transpose()
                .map_err(|_| Diagnostic::access_denied())?;
            ensure!(
                input.names.is_empty()
                    && input.profile.is_none()
                    && input.binding.is_none()
                    && app
                        .host
                        .parse::<std::net::SocketAddr>()
                        .is_ok_and(|addr| addr.ip().is_loopback()),
                Diagnostic::access_denied()
            );
            let station = app.station.lock().await.clone();
            return crate::portal::from_dashboard(
                &station,
                matches!(task, Some(PortalTask::Register)),
            )
            .await;
        }
        Op::Switch => ensure!(
            input.profile.is_some()
                && input.names.is_empty()
                && input.binding.is_none()
                && input.task.is_none(),
            Diagnostic::invalid_switch()
        ),
        Op::Admin => {
            ensure!(
                input.names.is_empty() && input.binding.is_none() && input.profile.is_none(),
                Diagnostic::invalid_admin_request()
            );
            let task = input
                .task
                .context(Diagnostic::missing_admin_task())?
                .parse::<ServerAction>()
                .ok();
            ensure!(
                input.token_name.is_none() || task == Some(ServerAction::Generate),
                Diagnostic::access_denied()
            );
            let task = task.context(Diagnostic::unknown_server_action())?;
            let station = app.station.lock().await.clone();
            let live = app.live.clone();
            let mut result = tokio::task::spawn_blocking(move || {
                let mut status = crate::cases::servers::admin(
                    &station,
                    if input.token_name.is_some() {
                        ServerAction::Issue
                    } else {
                        task
                    },
                    TokenOptions {
                        name: input.token_name.as_deref(),
                        grants: input.grants,
                        ttl_seconds: input.ttl_seconds,
                    },
                )?;
                if task != ServerAction::Status {
                    // Notify even if the requesting socket closes before reconciliation.
                    let revision = task
                        .changes_default_token()
                        .then(|| uuid::Uuid::new_v4().to_string());
                    if task == ServerAction::Generate {
                        status["token_revision"] = serde_json::json!(revision);
                    }
                    live.admin_changed(revision.as_deref());
                }
                Ok::<_, anyhow::Error>(status)
            })
            .await??;
            if let Err(error) = (app.reconcile)(&app).await {
                result["listen_error"] = serde_json::json!(Diagnostic::from_error(&error));
            }
            return Ok(result);
        }
        Op::Variables | Op::Runtime => {
            ensure!(
                app.host
                    .parse::<std::net::SocketAddr>()
                    .is_ok_and(|addr| addr.ip().is_loopback()),
                Diagnostic::access_denied()
            );
            return read(&app, input).await;
        }
        Op::Layout | Op::Logs | Op::Placement => return read(&app, input).await,
        Op::Status | Op::Bind => {
            let binding = input.action == Op::Bind;
            let mut station = app.station.lock().await.clone();
            if input.action == Op::Status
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
        Op::Up | Op::Stop | Op::Down | Op::Restart | Op::Action => {}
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
        tokio::task::spawn_blocking(move || {
            app.live.finish(&result);
            result
        })
        .await?
    })
    .await?
}

pub(in crate::handlers) async fn watch_status(
    app: &App,
    input: Input,
    partial: impl Fn(Value) + Send + 'static,
) -> Result<Value> {
    use crate::cases::workspaces::{Access, execute_locked};
    let mut station = app.station.lock().await.clone();
    tokio::task::spawn_blocking(move || {
        let profile = match input.profile {
            Some(id) if id.is_empty() => {
                workspaces::text(&station.config["default_profile"]).to_owned()
            }
            Some(id) => id,
            None => station.profile.clone(),
        };
        let data = execute_locked(
            &mut station,
            WorkspaceCommand {
                profile: &profile,
                operation: Op::Observe,
                names: &input.names,
                task: input.task.as_deref(),
                log_offset: input.log_offset,
            },
            Access::Watch {
                partial: &|data| partial(super::projection::project(data, Op::Observe)),
                permitted: None,
            },
        )?;
        Ok(super::projection::project(data, Op::Observe))
    })
    .await?
}
