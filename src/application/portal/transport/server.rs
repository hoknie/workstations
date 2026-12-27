use super::super::system_metric::SystemMetric;
use super::super::{Portal, access, api, engine, now};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Request, State, WebSocketUpgrade, ws::Message},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{any, get},
};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::timeout;

async fn guard(State(p): State<Portal>, req: Request, next: Next) -> Response {
    let h = req.headers();
    let host = p.configuration.origin.split_once("://").unwrap().1;
    let path = req.uri().path();
    let origin = h.get(header::ORIGIN);
    if h.get(header::HOST).is_none_or(|s| s != host)
        || origin.is_some_and(|v| v != p.configuration.origin.as_str())
        || (path == "/ws/portal" && origin.is_none())
        || (p.configuration.cfg["trusted_proxy"].is_string()
            && h.get("x-forwarded-proto").is_none_or(|v| v != "https"))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let request_id = uuid::Uuid::new_v4().to_string();
    let started = std::time::Instant::now();
    let method = req.method().clone();
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    headers.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    headers.insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; connect-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; object-src 'none'".parse().unwrap());
    headers.insert("x-request-id", request_id.parse().unwrap());
    if p.configuration.team {
        eprintln!(
            "{}",
            json!({"event":"portal.request","request_id":request_id,"time":now(),"method":method.as_str(),"status":response.status().as_u16(),"duration_ms":started.elapsed().as_millis()})
        );
    }
    response
}
async fn socket(State(p): State<Portal>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(4096)
        .on_upgrade(move |mut stream| async move {
            let Ok(Some(Ok(Message::Text(raw)))) =
                timeout(Duration::from_secs(5), stream.recv()).await
            else {
                return;
            };
            let Ok(data) = serde_json::from_str::<Value>(&raw) else {
                return;
            };
            let Some(token) = data["token"].as_str() else {
                return;
            };
            if access::authenticate_passive(&p, token).await.is_err() {
                return;
            }
            let mut events = p.lifecycle.events.subscribe();
            let mut heartbeat = tokio::time::interval(Duration::from_secs(
                p.configuration.cfg["intervals"]["heartbeat"]
                    .as_u64()
                    .unwrap_or(10)
                    .max(1),
            ));
            loop {
                let event = tokio::select! {
                _=heartbeat.tick()=>"heartbeat",
                _=events.recv()=>"refresh",
                msg=stream.recv()=>{if !matches!(msg,Some(Ok(Message::Pong(_)))){return}continue}
                };
                if access::authenticate_passive(&p, token).await.is_err() {
                    let _ = stream
                        .send(Message::Text(json!({"event":"expired"}).to_string().into()))
                        .await;
                    return;
                }
                if stream
                    .send(Message::Text(json!({"event":event}).to_string().into()))
                    .await
                    .is_err()
                {
                    return;
                }
            }
        })
}
async fn ready(State(p): State<Portal>) -> Response {
    if p.db.get(RecordKind::Meta, "version").await.is_ok() && p.settings().await.is_ok() {
        Json(json!({"ready":true})).into_response()
    } else {
        StatusCode::SERVICE_UNAVAILABLE.into_response()
    }
}
async fn metrics(State(p): State<Portal>, h: HeaderMap) -> Response {
    if let Ok(a) = access::authenticate(&p, api::bearer(&h)).await
        && a.admin
        && let Ok(data) = SystemMetric::snapshot(&p).await
    {
        return SystemMetric::COUNTERS
            .map(|metric| {
                let k = metric.as_ref();
                format!("ws_portal_{k} {}\n", data[k])
            })
            .concat()
            .into_response();
    }
    StatusCode::FORBIDDEN.into_response()
}
async fn shell(State(p): State<Portal>, req: Request<Body>) -> Response {
    if !req
        .uri()
        .path()
        .split('/')
        .nth(1)
        .is_some_and(|part| part.parse::<portal_domain::PortalPage>().is_ok())
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let html = include_str!("../../../../web/portal.html");
    if p.configuration.team {
        Html(html.replace("<html ", "<html data-team ")).into_response()
    } else {
        Html(html).into_response()
    }
}
pub fn router(p: Portal) -> Router {
    let mut routes = Router::new();
    if p.configuration.cfg["api_docs"] == true {
        routes = routes
            .route(
                "/docs",
                get(|| async {
                    // The standalone page uses sibling files. Keep the public HTTP paths stable.
                    Html(
                        include_str!("../../../../assets/portal.docs.html")
                            .replace(r#"href="portal.openapi.json""#, r#"href="/openapi.json""#)
                            .replace(r#"src="portal.docs.js""#, r#"src="/docs.js""#),
                    )
                }),
            )
            .route(
                "/docs.js",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "application/javascript")],
                        include_str!("../../../../assets/portal.docs.js"),
                    )
                }),
            );
    }
    routes
        .merge(access::routes())
        .merge(engine::routes())
        .route("/api/portal/{*path}", any(api::handle))
        .route("/ws/portal", get(socket))
        .route("/health/live", get(|| async { Json(json!({"live":true})) }))
        .route("/health/ready", get(ready))
        .route("/metrics", get(metrics))
        .route(
            "/portal-worker.js",
            get(|| async {
                use strum::VariantArray;
                let pages = json!(portal_domain::PortalPage::VARIANTS);
                (
                    [(header::CONTENT_TYPE, "application/javascript")],
                    include_str!("../../../../web/portal-worker.js")
                        .replace("/* PORTAL_PAGES */ []", &pages.to_string()),
                )
            }),
        )
        .route(
            "/portal.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "application/javascript")],
                    include_str!(concat!(env!("OUT_DIR"), "/portal.js")),
                )
            }),
        )
        .route(
            "/portal.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!(concat!(env!("OUT_DIR"), "/portal.css")),
                )
            }),
        )
        .route(
            "/openapi.json",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "application/json")],
                    include_str!("../../../../assets/portal.openapi.json"),
                )
            }),
        )
        .route(
            "/portal.ws.schema.json",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "application/json")],
                    include_str!("../../../../assets/portal.ws.schema.json"),
                )
            }),
        )
        .fallback(get(shell))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(middleware::from_fn_with_state(p.clone(), guard))
        .with_state(p)
}
