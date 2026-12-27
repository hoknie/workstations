use super::{
    Actor, authenticate, authenticate_passive, credentials::hash, manage, session, tests::fixture,
};
use crate::portal::access::policies::directory_view::DirectoryView;
use crate::portal::access::session_grant::SessionGrant;
use crate::portal::now;
use anyhow::Result;
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};

#[tokio::test]
async fn polling_preserves_idle_deadline_and_unprofiled_peers_respect_every_deny() -> Result<()> {
    let cfg = json!({"oidc":{"issuer":"https://issuer.test","client_id":"demo"}});
    let (p, dir) = fixture(cfg, true).await?;
    let user = json!({"id":"member","roles":["operator"],"grants":[{"workspace":"w","profile":"prod","resource":"api","deny":["restart"]}]});
    p.db.put(RecordKind::Users, "member", &user).await?;
    let token = session::issue(
        &p,
        &p.configuration.cfg,
        SessionGrant {
            identity: &user,
            groups: &Value::Null,
            authenticated: now(),
            parent: None,
        },
    )
    .await?;
    let id = hash(&token);
    let last = now() - 7100;
    p.db.put(RecordKind::Touch, &id, &json!({"last_used":last}))
        .await?;
    let a = authenticate_passive(&p, &token).await?;
    assert_eq!(
        p.db.get(RecordKind::Touch, &id).await?.unwrap()["last_used"],
        last
    );
    assert!(!a.allowed_unprofiled("w", "api", "restart"));
    assert!(a.allowed_unprofiled("w", "worker", "restart"));
    assert!(a.allowed("w", "dev", "api", "restart"));
    authenticate(&p, &token).await?;
    assert_ne!(
        p.db.get(RecordKind::Touch, &id).await?.unwrap()["last_used"],
        last
    );
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
async fn administrators_cannot_delegate_owner_powers_or_bypass_revocation() -> Result<()> {
    let cfg = json!({"oidc":{"issuer":"https://issuer.test","client_id":"demo"}});
    let (p, dir) = fixture(cfg, true).await?;
    let user = json!({"id":"admin","roles":["admin"]});
    p.db.put(RecordKind::Users, "admin", &user).await?;
    let token = session::issue(
        &p,
        &p.configuration.cfg,
        SessionGrant {
            identity: &user,
            groups: &Value::Null,
            authenticated: now(),
            parent: None,
        },
    )
    .await?;
    let a = authenticate(&p, &token).await?;
    let save = json!({"kind":"users","action":"save","value":{"id":"new","roles":["viewer"]}});
    manage(&p, &a, &save).await?;
    for entry in [
        json!({"id":"new","roles":["owner"]}),
        json!({"id":"new","grants":[{"allow":["config_edit"]}]}),
        json!({"id":"new","grants":[{"allow":["*"]}]}),
    ] {
        let change = json!({"kind":"users","action":"save","value":entry});
        assert!(manage(&p, &a, &change).await.is_err());
    }
    let demote = json!({"kind":"users","action":"save","value":{"id":"admin","roles":["viewer"]}});
    manage(&p, &Actor::root(), &demote).await?;
    assert!(manage(&p, &a, &save).await.is_err());
    let disable = json!({"kind":"users","action":"save","value":{"id":"admin","disabled":true}});
    manage(&p, &Actor::root(), &disable).await?;
    manage(&p, &Actor::root(), &demote).await?;
    assert!(authenticate(&p, &token).await.is_err());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
#[ignore = "uses personal and team Portal fixtures on loopback"]
async fn pairing_uses_only_granted_entries_and_clears_cache_on_revocation() -> Result<()> {
    use crate::portal::{organizations, server};
    let cfg = json!({"oidc":{"issuer":"https://issuer.test","client_id":"demo"},"cache_ttl":60});
    let (mut team, dir) = fixture(cfg, true).await?;
    let (personal, local) = fixture(json!({}), false).await?;
    let user = json!({"id":"member","grants":[{"workspace":"shared","allow":["view"]}]});
    team.db.put(RecordKind::Users, "member", &user).await?;
    for id in ["shared", "hidden"] {
        team.db
            .put(
                RecordKind::Workspace,
                id,
                &json!({"id":id,"name":id,"url":"https://example.test","token":"secret"}),
            )
            .await?;
    }
    let token = session::issue(
        &team,
        &team.configuration.cfg,
        SessionGrant {
            identity: &user,
            groups: &Value::Null,
            authenticated: now(),
            parent: None,
        },
    )
    .await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    team.configuration.origin = format!("http://{}", listener.local_addr()?);
    let app = server::router(team.clone());
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let ticket = team
        .client
        .post(format!("{}/api/portal/pair", team.configuration.origin))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    let org = organizations::save(
        &personal,
        &json!({"name":"Team","url":team.configuration.origin}),
    )
    .await?;
    let id = org["id"].as_str().unwrap();
    let wrong = organizations::session(&personal, id, Some(" join.test.value "))
        .await
        .unwrap_err();
    assert_eq!(
        wrong.downcast_ref(),
        Some(&crate::portal::PortalError::AgentTokenInsteadOfCode)
    );
    let code = format!(" {}\n", ticket["code"].as_str().unwrap());
    organizations::session(&personal, id, Some(&code)).await?;
    let replay = organizations::session(&personal, id, ticket["code"].as_str())
        .await
        .unwrap_err();
    assert_eq!(
        replay.downcast_ref(),
        Some(&crate::portal::PortalError::PairRejected)
    );
    let mut rows = vec![];
    organizations::merge(
        &personal,
        &mut rows,
        crate::portal::RemoteCollection::Workspaces,
    )
    .await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], format!("{id}~shared"));
    assert_eq!(
        rows[0]["organization_user"],
        authenticate(&team, &token).await?.id
    );
    assert!(rows[0].get("token").is_none());
    assert_eq!(personal.db.list(RecordKind::OrgCatalog).await?.len(), 1);
    team.db.remove(RecordKind::Sessions, &hash(&token)).await?;
    rows.clear();
    organizations::merge(
        &personal,
        &mut rows,
        crate::portal::RemoteCollection::Workspaces,
    )
    .await;
    assert!(rows.is_empty());
    assert!(personal.db.list(RecordKind::OrgCatalog).await?.is_empty());
    assert!(personal.db.list(RecordKind::OrgSession).await?.is_empty());
    assert!(
        authenticate(&personal, &personal.configuration.token)
            .await
            .is_ok()
    );
    task.abort();
    std::fs::remove_dir_all(dir)?;
    std::fs::remove_dir_all(local)?;
    Ok(())
}

#[tokio::test]
async fn documented_group_can_restart_only_the_sandbox_api() -> Result<()> {
    let snippet = include_str!("../../../../docs/portal/access.md")
        .split_once("```yaml\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    let settings: Value = yaml_serde::from_str(snippet)?;
    let (p, dir) = fixture(settings, true).await?;
    let user = json!({"id":"member"});
    let a = super::directory::resolve(
        DirectoryView {
            portal: &p,
            settings: &p.configuration.cfg,
        },
        &user,
        &json!(["engineering"]),
    )
    .await?;
    for op in ["view", "logs", "restart"] {
        assert!(a.allowed("sandbox", "dev", "api", op));
        assert_eq!(a.allowed("sandbox", "dev", "i:db", op), op == "view");
        assert!(!a.allowed("sandbox", "prod", "api", op));
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
async fn stale_admin_gets_a_login_challenge_only_for_permitted_sensitive_requests() -> Result<()> {
    use crate::portal::api;
    use axum::{
        body::{Body, to_bytes},
        extract::{Path, State},
        http::{HeaderMap, Method, StatusCode, header},
    };
    let cfg = json!({"oidc":{"issuer":"https://issuer.test","client_id":"demo"}});
    let (p, dir) = fixture(cfg, true).await?;
    for role in ["admin", "viewer"] {
        let user = json!({"id":role,"roles":[role]});
        p.db.put(RecordKind::Users, role, &user).await?;
        let token = session::issue(
            &p,
            &p.configuration.cfg,
            SessionGrant {
                identity: &user,
                groups: &Value::Null,
                authenticated: now() - 901,
                parent: None,
            },
        )
        .await?;
        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, format!("Bearer {token}").parse()?);
        for (method, path) in [
            (Method::GET, "config"),
            (Method::GET, "config/history"),
            (Method::POST, "backups"),
            (Method::GET, "backups/missing"),
            (Method::GET, "backups"),
        ] {
            let list = path == "backups" && method == Method::GET;
            let mut incoming = axum::extract::Request::new(Body::empty());
            *incoming.method_mut() = method;
            *incoming.headers_mut() = headers.clone();
            let response = api::handle(State(p.clone()), Path(path.to_owned()), incoming).await;
            if role == "admin" && list {
                assert_eq!(response.status(), StatusCode::OK);
                continue;
            }
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
            let body: Value = serde_json::from_slice(&to_bytes(response.into_body(), 4096).await?)?;
            assert_eq!(body["code"] == "reauth_required", role == "admin");
        }
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
