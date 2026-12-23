use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

pub fn error(code: StatusCode, message: workspaces::Diagnostic) -> Response {
    (code, Json(json!({"error":message}))).into_response()
}
