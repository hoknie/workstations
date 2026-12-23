use crate::handlers::{
    response::workspace::error,
    workspaces::{execute, snapshot},
};
use infrastructure::providers::application_state::ApplicationState;
use workspaces::Diagnostic;

use axum::{
    Router,
    body::Body,
    extract::{DefaultBodyLimit, State},
    http::{Request, StatusCode, header},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
};

use std::sync::Arc;
use tokio::sync::Mutex;

#[cfg(debug_assertions)]
const CSP: &str =
    "default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'";
#[cfg(not(debug_assertions))]
const CSP: &str = "default-src 'self'; frame-ancestors 'none'; base-uri 'none'";

#[derive(Clone)]
pub(crate) struct App {
    pub publication: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
    pub live: crate::handlers::live::Hub,
    pub host: String,
    pub auth: String,
    pub station: Arc<Mutex<ApplicationState>>,
}
async fn guard(State(app): State<App>, mut req: Request<Body>, next: Next) -> Response {
    let h = req.headers();
    let api = req.uri().path();
    let peer = matches!(api, "/api/v1/snapshot" | "/api/v1/resource");
    let invalid_auth = h
        .get(header::AUTHORIZATION)
        .is_none_or(|v| v != app.auth.as_str());
    let wrong_origin = h
        .get(header::ORIGIN)
        .is_none_or(|v| v != format!("http://{}", app.host).as_str());
    let expected = app.host.as_str();
    let valid_host = h.get(header::HOST).is_some_and(|v| {
        v == expected || (peer && expected.strip_suffix(":443").is_some_and(|host| v == host))
    });
    if !valid_host
        || (matches!(api, "/ws" | "/session") && wrong_origin)
        || (api == "/api" && (wrong_origin || invalid_auth))
        || (peer && h.contains_key(header::ORIGIN))
    {
        return error(StatusCode::FORBIDDEN, Diagnostic::reopen_link());
    }
    if peer {
        let Some(token) = h
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::to_owned)
        else {
            return error(StatusCode::FORBIDDEN, Diagnostic::access_denied());
        };
        let station = app.station.lock().await.clone();
        let Ok(Ok(Some(grants))) =
            tokio::task::spawn_blocking(move || crate::cases::servers::authorize(&station, &token))
                .await
        else {
            return error(StatusCode::FORBIDDEN, Diagnostic::access_denied());
        };
        req.extensions_mut().insert(grants);
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response
        .headers_mut()
        .insert(header::CONTENT_SECURITY_POLICY, CSP.parse().unwrap());
    response
}
pub(super) fn snapshot_router(app: App) -> Router {
    Router::new()
        .route("/api/v1/snapshot", get(snapshot))
        .route(
            "/api/v1/resource",
            post(crate::handlers::workspaces::resource),
        )
        .layer(DefaultBodyLimit::max(16384))
        .route_layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app)
}
pub(crate) fn router(app: App, local_session: bool, js: Vec<u8>, css: Vec<u8>) -> Router {
    let mut routes = Router::new();
    let mut html = include_str!("../../../web/index.html").to_owned();
    if local_session {
        html = html.replacen("<html ", "<html data-local-session ", 1);
        routes = routes.route(
            "/session",
            post(|State(app): State<App>| async move {
                app.auth
                    .strip_prefix("Bearer ")
                    .unwrap_or_default()
                    .to_owned()
            }),
        );
    }
    routes
        .route("/", get(move || async move { axum::response::Html(html) }))
        .route(
            "/app.js",
            get(move || async { ([(header::CONTENT_TYPE, "text/javascript")], js) }),
        )
        .route(
            "/app.css",
            get(move || async { ([(header::CONTENT_TYPE, "text/css")], css) }),
        )
        .route("/ws", get(crate::handlers::socket::upgrade))
        .route("/api", post(execute))
        .route("/api/v1/snapshot", get(snapshot))
        .route(
            "/api/v1/resource",
            post(crate::handlers::workspaces::resource),
        )
        .layer(DefaultBodyLimit::max(16384))
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app)
}
#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;
    use tower::ServiceExt;

    #[tokio::test]
    async fn loopback_guard_and_preview_are_independent() {
        let app = App {
            publication: Default::default(),
            live: Default::default(),
            host: "127.0.0.1:7310".into(),
            auth: "Bearer test".into(),
            station: Arc::new(Mutex::new(
                ApplicationState::load(
                    "config/config.example.yaml".as_ref(),
                    None,
                    "development".into(),
                    Default::default(),
                )
                .unwrap(),
            )),
        };
        let routes = router(app, false, vec![], vec![]);
        let page = Request::get("/")
            .header("Host", "127.0.0.1:7310")
            .body(Body::empty())
            .unwrap();
        let page = routes.clone().oneshot(page).await.unwrap();
        let policy = page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .split("; ")
            .collect::<Vec<_>>();
        let mut expected = vec![
            "default-src 'self'",
            "frame-ancestors 'none'",
            "base-uri 'none'",
        ];
        if cfg!(debug_assertions) {
            expected.insert(1, "style-src 'self' 'unsafe-inline'");
        }
        assert_eq!(policy, expected);
        let request = Request::get("/ws")
            .header("Host", "127.0.0.1:7310")
            .header("Origin", "http://elsewhere")
            .body(Body::empty())
            .unwrap();
        assert_eq!(routes.clone().oneshot(request).await.unwrap().status(), 403);
        for (key, status) in [("test", 403), ("reader", 403)] {
            let req = Request::get("/api/v1/snapshot")
                .header("Host", "127.0.0.1:7310")
                .header("Authorization", format!("Bearer {key}"))
                .body(Body::empty())
                .unwrap();
            assert_eq!(routes.clone().oneshot(req).await.unwrap().status(), status);
        }
        for (host, origin, auth, action, status) in [
            (
                "invalid",
                "http://127.0.0.1:7310",
                "Bearer test",
                "status",
                403,
            ),
            (
                "127.0.0.1:7310",
                "http://elsewhere",
                "Bearer test",
                "status",
                403,
            ),
            (
                "127.0.0.1:7310",
                "http://127.0.0.1:7310",
                "Bearer bad",
                "status",
                403,
            ),
            (
                "127.0.0.1:7310",
                "http://127.0.0.1:7310",
                "Bearer test",
                "status",
                200,
            ),
            (
                "127.0.0.1:7310",
                "http://127.0.0.1:7310",
                "Bearer test",
                "down",
                400,
            ),
            (
                "127.0.0.1:7310",
                "http://127.0.0.1:7310",
                "Bearer test",
                "unknown-operation",
                400,
            ),
            (
                "127.0.0.1:7310",
                "http://127.0.0.1:7310",
                "Bearer test",
                "malformed",
                400,
            ),
        ] {
            let request = Request::post("/api")
                .header("Host", host)
                .header("Origin", origin)
                .header("Authorization", auth)
                .header("Content-Type", "application/json")
                .body(Body::from(if action == "malformed" {
                    "{".to_owned()
                } else {
                    json!({"action":action}).to_string()
                }))
                .unwrap();
            let response = routes.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), status);
            if status != 200 {
                let bytes = axum::body::to_bytes(response.into_body(), 4096)
                    .await
                    .unwrap();
                let error: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                let code = match action {
                    "down" => "preview_read_only",
                    "unknown-operation" => "unsupported_operation",
                    "malformed" => "invalid_request",
                    _ => "reopen_link",
                };
                assert_eq!(error, json!({"error":{"code":code,"params":{}}}));
            }
        }
    }
}
