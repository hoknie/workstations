use super::{connections, enrollment};
use crate::portal::{Portal, PortalError, access, error_response};
use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{Path, State, WebSocketUpgrade},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde_json::{Value, json};

fn bearer(headers: &HeaderMap) -> Result<&str> {
    headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .context("authentication required")
}

fn respond(result: Result<Value>) -> Response {
    match result {
        Ok(v) => Json(v).into_response(),
        Err(e) if e.downcast_ref::<PortalError>() == Some(&PortalError::Denied) => (
            StatusCode::FORBIDDEN,
            Json(json!({"error":"portal.enrollmentDenied"})),
        )
            .into_response(),
        Err(e) if e.is::<PortalError>() => error_response::error_response(e),
        Err(_) => (
            StatusCode::FORBIDDEN,
            Json(json!({"error":"portal.registrationFailed"})),
        )
            .into_response(),
    }
}

async fn issue(State(p): State<Portal>, h: HeaderMap, Json(body): Json<Value>) -> Response {
    respond(
        async {
            let actor = access::authenticate(&p, bearer(&h)?).await?;
            enrollment::issue(&p, &actor, &body).await
        }
        .await,
    )
}

async fn revoke_pending(State(p): State<Portal>, Path(id): Path<String>, h: HeaderMap) -> Response {
    respond(
        async {
            let actor = access::authenticate(&p, bearer(&h)?).await?;
            enrollment::revoke_pending(&p, &actor, &id).await
        }
        .await,
    )
}

async fn revoke(State(p): State<Portal>, Path(id): Path<String>, h: HeaderMap) -> Response {
    respond(
        async {
            let actor = access::authenticate(&p, bearer(&h)?).await?;
            enrollment::revoke(&p, &actor, &id).await
        }
        .await,
    )
}

async fn join(State(p): State<Portal>, h: HeaderMap) -> Response {
    respond(
        async {
            anyhow::ensure!(!h.contains_key("origin"), "browser not allowed");
            enrollment::redeem(&p, bearer(&h)?).await
        }
        .await,
    )
}

async fn attach(State(p): State<Portal>, h: HeaderMap, ws: WebSocketUpgrade) -> Response {
    if !h.contains_key("origin")
        && let Ok(token) = bearer(&h)
        && let Ok(id) = enrollment::connected(&p, token).await
    {
        return ws
            .max_message_size(super::client::MAX)
            .on_upgrade(move |socket| connections::serve(p, id, socket));
    }
    StatusCode::FORBIDDEN.into_response()
}

pub(crate) fn routes() -> Router<Portal> {
    Router::new()
        .route("/api/portal/enrollments", post(issue))
        .route("/api/portal/enrollments/{id}", delete(revoke))
        .route(
            "/api/portal/enrollments/{id}/pending",
            delete(revoke_pending),
        )
        .route("/api/portal/join", post(join))
        .route("/ws/portal/agent", get(attach))
}
