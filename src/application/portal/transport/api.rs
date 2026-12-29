use super::super::error_response::{error_response, reauthenticate};
use super::super::{Caller, Portal, access, backup};

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::json;
pub(in crate::portal) fn bearer(h: &HeaderMap) -> &str {
    h.get("authorization")
        .and_then(|s| s.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or_default()
}
pub async fn handle(
    State(p): State<Portal>,
    Path(path): Path<String>,
    incoming: axum::extract::Request,
) -> Response {
    use axum::extract::FromRequest;
    let method = incoming.method().clone();
    let h = incoming.headers().clone();
    let body = match axum::body::Bytes::from_request(incoming, &p).await {
        Ok(body) => body,
        Err(rejection) => return rejection.into_response(),
    };

    let token = bearer(&h);
    let auth = if h.get("x-portal-passive").is_some_and(|v| v == "1") {
        access::authenticate_passive(&p, token).await
    } else {
        access::authenticate(&p, token).await
    };
    let Ok(a) = auth else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error":"Sign in required"})),
        )
            .into_response();
    };
    let value = if body.is_empty() {
        json!({})
    } else if let Ok(v) = serde_json::from_slice(&body) {
        v
    } else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !value.is_object() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let parts = path.split('/').collect::<Vec<_>>();
    if let ["workspaces", id] = parts.as_slice()
        && method == Method::GET
        && !id.contains('~')
        && h.get("accept").is_some_and(|v| v == "application/x-ndjson")
    {
        return stream_status(p, a, (*id).to_owned()).await;
    }
    if let ["backups", id] = parts.as_slice()
        && method == Method::GET
    {
        if !a.admin || !a.allowed("", "", "", authorization::Action::Backup) {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({"error":"Access denied"})),
            )
                .into_response();
        }
        if !a.recent() {
            return reauthenticate();
        }
        return match backup::read(&p, id).await {
            Ok(bytes) => bytes.into_response(),
            Err(_) => StatusCode::NOT_FOUND.into_response(),
        };
    }
    match (Caller {
        portal: &p,
        actor: &a,
        token,
    })
    .request(method, &parts, &value)
    .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => error_response(e),
    }
}

// Wait for the first authorized frame so access and lookup errors retain their HTTP status.
async fn stream_status(portal: Portal, actor: crate::portal::Actor, id: String) -> Response {
    use crate::portal::{PortalError, engine::Mode};
    use futures_util::stream;
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    tokio::spawn(async move {
        let result = portal
            .workspace_status(&actor, &id, Mode::Stream(tx.clone()))
            .await;
        let _ = tx
            .send(result.map(|snapshot| json!({"complete":snapshot})))
            .await;
    });
    let first = match rx.recv().await {
        Some(Ok(data)) => data,
        Some(Err(err)) => return error_response(err),
        None => return error_response(PortalError::WorkspaceUnavailable.into()),
    };
    let frames = stream::unfold((Some(first), rx), |(first, mut rx)| async move {
        let frame = match first {
            Some(data) => data,
            None => rx.recv().await?.ok()?,
        };
        let line = format!("{frame}\n");
        Some((Ok::<_, std::convert::Infallible>(line), (None, rx)))
    });
    (
        [
            ("content-type", "application/x-ndjson"),
            ("cache-control", "no-store"),
        ],
        axum::body::Body::from_stream(frames),
    )
        .into_response()
}
