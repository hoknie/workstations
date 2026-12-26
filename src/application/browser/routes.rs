use super::BrowserAccess;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::Response,
    routing::post,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::sync::{Arc, Mutex};

type Access = Arc<Mutex<BrowserAccess>>;

// Mounted only on the private loopback listeners, never on peer or SSO routes.
pub(crate) fn routes(access: Access) -> Router {
    Router::new()
        .route("/browser/challenge", post(challenge))
        .route("/browser/session", post(session))
        .layer(DefaultBodyLimit::max(2048))
        .layer(middleware::from_fn_with_state(access.clone(), guard))
        .with_state(access)
}

async fn guard(
    State(access): State<Access>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let origin = access.lock().unwrap().origin.clone();
    let host = origin.split_once("://").ok_or(StatusCode::FORBIDDEN)?.1;
    if req.headers().get(header::HOST).is_none_or(|v| v != host)
        || req
            .headers()
            .get(header::ORIGIN)
            .is_none_or(|v| v != origin.as_str())
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    Ok(response)
}

async fn challenge(State(access): State<Access>) -> Result<String, StatusCode> {
    access
        .lock()
        .unwrap()
        .challenge()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)
}

async fn session(
    State(access): State<Access>,
    Json(input): Json<Value>,
) -> Result<String, StatusCode> {
    let field = |name: &str| input[name].as_str().ok_or(StatusCode::BAD_REQUEST);
    let key = field("key")?;
    let public = STANDARD.decode(key).map_err(|_| StatusCode::BAD_REQUEST)?;
    let signature = STANDARD
        .decode(field("signature")?)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut access = access.lock().unwrap();
    if !access.verify(field("challenge")?, &public, &signature) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if let Some(code) = input["code"].as_str() {
        access
            .pair(code, key)
            .map_err(|_| StatusCode::UNAUTHORIZED)?;
    } else if !access.trusted(key) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(access.token.clone())
}
