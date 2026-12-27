use super::{
    Actor, admin, authenticate,
    credentials::{hash, random},
    login, oidc,
};
use crate::portal::PortalError;
use crate::portal::access::policies::directory_view::DirectoryView;
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use crate::portal::{Portal, now};
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};

pub(crate) fn routes() -> Router<Portal> {
    Router::new()
        .route("/api/portal/bootstrap", post(setup))
        .route("/api/portal/login", get(redirect).post(begin))
        .route("/api/portal/callback", get(callback))
        .route("/api/portal/logout", post(logout))
        .route("/api/portal/pair", post(pair))
        .route("/api/portal/redeem", post(redeem))
        .route("/api/portal/admin", get(overview).post(manage))
        .route("/api/portal/sessions", get(sessions).post(revoke))
}

fn response(result: Result<Value>) -> Response {
    match result {
        Ok(data) => Json(data).into_response(),
        Err(e) if e.downcast_ref::<PortalError>() == Some(&PortalError::SignInAgain) => {
            crate::portal::error_response::reauthenticate()
        }
        Err(_) => (
            StatusCode::FORBIDDEN,
            Json(json!({"error":"Access denied"})),
        )
            .into_response(),
    }
}

async fn actor(p: &Portal, h: &HeaderMap) -> Result<Actor> {
    let token = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .context("missing token")?;
    if h.get("x-portal-passive").is_some_and(|v| v == "1") {
        super::authenticate_passive(p, token).await
    } else {
        authenticate(p, token).await
    }
}

async fn redirect(State(p): State<Portal>) -> Response {
    start(&p, &Value::Null, true).await
}

async fn begin(State(p): State<Portal>, Json(input): Json<Value>) -> Response {
    start(&p, &input, false).await
}

async fn start(p: &Portal, input: &Value, redirect: bool) -> Response {
    match oidc::begin(p, input).await {
        Ok((url, browser)) => {
            let secure = if p.configuration.origin.starts_with("https://") {
                "; Secure"
            } else {
                ""
            };
            let cookie = format!(
                "ws_oidc={browser}; HttpOnly; Path=/api/portal/callback; Max-Age=300; SameSite=Lax{secure}"
            );
            let reply = if redirect {
                Redirect::to(&url).into_response()
            } else {
                Json(json!({"url":url})).into_response()
            };
            ([(header::SET_COOKIE, cookie)], reply).into_response()
        }
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":"Sign-in unavailable"})),
        )
            .into_response(),
    }
}

async fn callback(
    State(p): State<Portal>,
    headers: HeaderMap,
    Query(params): Query<Value>,
) -> Response {
    let cookie = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').find_map(|v| v.trim().strip_prefix("ws_oidc=")));
    let target = if let Some(browser) = cookie
        && let Ok(token) = login::finish(&p, browser, &params).await
    {
        format!("/#token={token}")
    } else {
        "/#login_failed=1".to_string()
    };
    (
        [
            (
                header::SET_COOKIE,
                "ws_oidc=; HttpOnly; Path=/api/portal/callback; Max-Age=0; SameSite=Lax",
            ),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        Redirect::to(&target),
    )
        .into_response()
}

async fn overview(State(p): State<Portal>, h: HeaderMap) -> Response {
    response(async { admin::overview(&p, &actor(&p, &h).await?).await }.await)
}

async fn manage(State(p): State<Portal>, h: HeaderMap, Json(input): Json<Value>) -> Response {
    response(async { admin::manage(&p, &actor(&p, &h).await?, &input).await }.await)
}

async fn logout(State(p): State<Portal>, h: HeaderMap) -> Response {
    response(
        async {
            let user = actor(&p, &h).await?;
            let key = user
                .authentication
                .session
                .as_deref()
                .context("missing session")?;
            p.db.remove(RecordKind::Sessions, key).await?;
            p.audit(
                &user,
                AuditEvent::Logout,
                "session",
                AuditOutcome::Succeeded,
            )
            .await?;
            Ok(json!({}))
        }
        .await,
    )
}

async fn sessions(State(p): State<Portal>, h: HeaderMap) -> Response {
    response(
        async {
            let a = actor(&p, &h).await?;
            if a.authentication.local {
                return Ok(json!([]));
            }
            let id = a.authentication.session.context("missing session")?;
            let s =
                p.db.get(RecordKind::Sessions, &id)
                    .await?
                    .context("missing session")?;
            let mut rows = admin::rows(
                DirectoryView {
                    portal: &p,
                    settings: &p.settings().await?,
                },
                super::admin_kind::AdminKind::Sessions,
                Some(s["user"].as_str().context("invalid session")?),
            )
            .await?;
            for row in &mut rows {
                row["current"] = json!(row["id"] == id);
            }
            Ok(json!(rows))
        }
        .await,
    )
}

async fn revoke(State(p): State<Portal>, h: HeaderMap, Json(input): Json<Value>) -> Response {
    response(
        async {
            let a = actor(&p, &h).await?;
            let id = input["id"].as_str().context("missing id")?;
            let own =
                p.db.get(
                    RecordKind::Sessions,
                    a.authentication
                        .session
                        .as_deref()
                        .context("missing session")?,
                )
                .await?
                .context("missing session")?;
            let target =
                p.db.get(RecordKind::Sessions, id)
                    .await?
                    .context("missing session")?;
            ensure!(
                target["user"] == own["user"] && target["issuer"] == own["issuer"],
                "access denied"
            );
            p.db.remove(RecordKind::Sessions, id).await?;
            p.audit(&a, AuditEvent::Revoke, "session", AuditOutcome::Succeeded)
                .await?;
            Ok(json!({}))
        }
        .await,
    )
}

async fn pair(State(p): State<Portal>, h: HeaderMap) -> Response {
    response(
        async {
            let a = actor(&p, &h).await?;
            let session = a
                .authentication
                .session
                .as_deref()
                .context("missing session")?;
            ensure!(
                a.recent()
                    && p.db
                        .get(RecordKind::Sessions, session)
                        .await?
                        .is_some_and(|v| v["parent"].is_null()),
                PortalError::SignInAgain
            );
            let code = random();
            p.db.put(
                RecordKind::Pair,
                &hash(&code),
                &json!({"id":hash(&code),"session":session,"expires":now()+120}),
            )
            .await?;
            Ok(json!({"code":code}))
        }
        .await,
    )
}

async fn redeem(State(p): State<Portal>, Json(input): Json<Value>) -> Response {
    response(login::redeem(&p, input["code"].as_str().unwrap_or_default().trim()).await)
}

async fn setup(State(p): State<Portal>, Json(input): Json<Value>) -> Response {
    response(super::setup::configure(&p, &input).await)
}
