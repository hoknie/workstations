use super::{Actor, authenticate, bootstrap, credentials::hash, login, manage, oidc, session};
use crate::portal::{Portal, now};
use anyhow::Result;
use axum::{
    Json, Router,
    extract::Form,
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as b64};
use infrastructure::portal::RecordKind;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};
use serde_json::{Value, json};
use std::{collections::HashMap, path::PathBuf, sync::Arc};
use tokio::net::TcpListener;
use url::Url;
use uuid::Uuid;

pub(super) async fn fixture(cfg: Value, team: bool) -> Result<(Portal, PathBuf)> {
    let dir = std::env::temp_dir().join(format!("ws-identity-{}", Uuid::new_v4()));
    let p = Portal::new(
        dir.clone(),
        dir.join("portal.yaml"),
        cfg,
        team,
        "http://127.0.0.1:7321".into(),
    )
    .await?;
    Ok((p, dir))
}

fn signed(key: &EcdsaKeyPair, c: Value) -> String {
    let header = b64.encode(br#"{"alg":"ES256","kid":"test"}"#);
    let content = format!("{header}.{}", b64.encode(c.to_string()));
    let signature = key.sign(&SystemRandom::new(), content.as_bytes()).unwrap();
    format!("{content}.{}", b64.encode(signature.as_ref()))
}

async fn provider() -> Result<String> {
    let socket = TcpListener::bind("127.0.0.1:0").await?;
    let issuer = format!("http://{}", socket.local_addr()?);
    let discovery = json!({"issuer":issuer,"authorization_endpoint":format!("{issuer}/auth"),
        "token_endpoint":format!("{issuer}/token"),"jwks_uri":format!("{issuer}/keys")});
    let algorithm = &ECDSA_P256_SHA256_FIXED_SIGNING;
    let rng = SystemRandom::new();
    let material = EcdsaKeyPair::generate_pkcs8(algorithm, &rng).unwrap();
    let key = Arc::new(EcdsaKeyPair::from_pkcs8(algorithm, material.as_ref(), &rng).unwrap());
    let public = key.public_key().as_ref();
    let jwks = json!({"keys":[{"use":"sig","kid":"test","alg":"ES256","kty":"EC","crv":"P-256",
        "x":b64.encode(&public[1..33]),"y":b64.encode(&public[33..])}]});
    let url = issuer.clone();
    let app = Router::new()
        .route(
            "/.well-known/openid-configuration",
            get(move || async move { Json(discovery) }),
        )
        .route("/keys", get(move || async move { Json(jwks) }))
        .route(
            "/token",
            post(move |Form(f): Form<HashMap<String, String>>| async move {
                let (mode, nonce) = f["code"].split_once(':').unwrap();
                assert_eq!(f["grant_type"], "authorization_code");
                assert_eq!(f["code_verifier"].len(), 64);
                let claims = json!({"iss":url,"aud":"portal","sub":"dev","nonce":nonce,"iat":now(),
                "groups":["team"],"email":"dev@example.org","email_verified":true,"exp":now()+600});
                let mut claims = claims;
                match mode {
                    "wrong" => claims["iss"] = json!("https://foreign.example.org"),
                    "expired" => claims["exp"] = json!(now() - 1),
                    "client" => claims["aud"] = json!("elsewhere"),
                    _ => {}
                }
                Json(json!({"id_token":signed(&key,claims)}))
            }),
        );
    tokio::spawn(async move {
        axum::serve(socket, app).await.unwrap();
    });
    Ok(issuer)
}

async fn flow(p: &Portal, input: &Value, mode: &str) -> Result<(String, Value)> {
    let (url, browser) = oidc::begin(p, input).await?;
    let params = Url::parse(&url)?
        .query_pairs()
        .into_owned()
        .collect::<HashMap<_, _>>();
    assert_eq!(params["code_challenge_method"], "S256");
    assert_eq!(
        params["redirect_uri"],
        "http://127.0.0.1:7321/api/portal/callback"
    );
    Ok((
        browser,
        json!({"state":params["state"],"code":format!("{mode}:{}",params["nonce"])}),
    ))
}

#[tokio::test]
#[ignore = "portal integration suite starts a loopback OIDC provider"]
async fn oidc_validates_provider_nonce_session_binding_and_one_time_owner() -> Result<()> {
    let issuer = provider().await?;
    let (p, dir) = fixture(json!({"oidc":{"issuer":issuer,"client_id":"portal"}}), true).await?;
    let link = bootstrap(&p).await?;
    let ticket = json!({"bootstrap":link.split_once('=').unwrap().1});
    for mode in ["wrong", "client", "expired"] {
        let (cookie, query) = flow(&p, &ticket, mode).await?;
        assert!(login::finish(&p, &cookie, &query).await.is_err());
    }
    let (_, query) = flow(&p, &ticket, "ok").await?;
    assert!(login::finish(&p, "wrong-cookie", &query).await.is_err());
    let (cookie, mut query) = flow(&p, &ticket, "ok").await?;
    query["code"] = json!("ok:wrong");
    assert!(login::finish(&p, &cookie, &query).await.is_err());
    let (cookie, query) = flow(&p, &ticket, "ok").await?;
    let token = login::finish(&p, &cookie, &query).await?;
    assert!(authenticate(&p, &token).await?.admin);
    assert!(login::finish(&p, &cookie, &query).await.is_err());
    let (cookie, query) = flow(&p, &ticket, "ok").await?;
    assert!(login::finish(&p, &cookie, &query).await.is_err());
    p.db.remove(RecordKind::Sessions, &hash(&token)).await?;
    assert!(authenticate(&p, &token).await.is_err());
    let (local, home) = fixture(
        json!({"oidc":{"issuer":"https://unreachable.invalid"}}),
        false,
    )
    .await?;
    assert!(authenticate(&local, &local.token).await?.local);
    assert!(authenticate(&local, &token).await.is_err());
    std::fs::remove_dir_all(home)?;
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
async fn live_permissions_expiry_and_delegation() -> Result<()> {
    let cfg = json!({"oidc":{"issuer":"https://issuer.test","client_id":"demo"},
      "groups":[{"id":"engineering","external":["backend"],"grants":[{"resource":"api","allow":["view","restart"]},{"resource":"i:db","allow":["view"],"deny":["logs"]}]}]});
    let (p, dir) = fixture(cfg, true).await?;
    let user = json!({"id":"dev","grants":[{"allow":["logs"],"resource":"i:db"}]});
    p.db.put(RecordKind::Users, "dev", &user).await?;
    let token = session::issue(&p, &p.cfg, &user, &json!(["backend"]), now(), None).await?;
    let actor = authenticate(&p, &token).await?;
    assert!(actor.allowed("w", "prod", "api", "restart"));
    assert!(actor.allowed("w", "prod", "i:db", "view"));
    assert!(!actor.allowed("w", "prod", "i:db", "logs"));
    assert!(!actor.allowed("w", "prod", "i:db", "restart"));
    assert!(
        manage(
            &p,
            &actor,
            &json!({"kind":"groups","action":"remove","value":{"id":"engineering"}})
        )
        .await
        .is_err()
    );
    let id = hash(&token);
    p.db.put(
        RecordKind::Pair,
        &hash("code"),
        &json!({"session":id,"expires":now()+60}),
    )
    .await?;
    let result = login::redeem(&p, "code").await?;
    assert!(login::redeem(&p, "code").await.is_err());
    let delegated = result["token"].as_str().unwrap();
    assert_eq!(authenticate(&p, delegated).await?.id, actor.id);
    p.db.put(
        RecordKind::Users,
        "dev",
        &json!({"id":"dev","disabled":true}),
    )
    .await?;
    assert!(authenticate(&p, &token).await.is_err());
    p.db.put(RecordKind::Users, "dev", &user).await?;
    p.db.put(RecordKind::Touch, &id, &json!({"last_used":now()-7300}))
        .await?;
    assert!(authenticate(&p, delegated).await.is_err());
    assert!(authenticate(&p, &token).await.is_err());
    p.db.remove(RecordKind::Sessions, &id).await?;
    assert!(authenticate(&p, delegated).await.is_err());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
async fn service_credentials_rotate_without_showing_secrets() -> Result<()> {
    let (p, dir) = fixture(json!({}), true).await?;
    let issue =
        json!({"kind":"tokens","action":"save","value":{"name":"robot","roles":["operator"]}});
    let created = manage(&p, &Actor::root(), &issue).await?;
    let old = created["secret"].as_str().unwrap();
    let service = authenticate(&p, old).await?;
    assert!(!service.admin);
    assert!(!service.allowed("w", "dev", "api", "reveal"));
    assert!(service.allowed("w", "dev", "api", "start"));
    let list = manage(
        &p,
        &Actor::root(),
        &json!({"kind":"tokens","action":"list"}),
    )
    .await?;
    assert!(list[0]["digest"].is_null() && !list.to_string().contains(old));
    let mut request = json!({"kind":"tokens","action":"rotate","value":{"id":created["id"]}});
    let rotation = manage(&p, &Actor::root(), &request).await?;
    assert!(authenticate(&p, old).await.is_err());
    let new = rotation["secret"].as_str().unwrap();
    assert!(authenticate(&p, new).await.is_ok());
    request["action"] = json!("remove");
    manage(&p, &Actor::root(), &request).await?;
    assert!(authenticate(&p, new).await.is_err());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
#[ignore = "portal integration suite starts a loopback OIDC provider"]
async fn invitation_and_membership_removal_are_effective_with_auto_join() -> Result<()> {
    let issuer = provider().await?;
    let (p, dir) = fixture(
        json!({"oidc":{"issuer":issuer,"client_id":"portal","auto_join":true}}),
        true,
    )
    .await?;
    let created=manage(&p,&Actor::root(),&json!({"kind":"invitations","action":"save","value":{"email":"dev@example.org","roles":["operator"]}})).await?;
    let ticket = json!({"invite":created["link"].as_str().unwrap().split_once('=').unwrap().1});
    let (cookie, query) = flow(&p, &ticket, "ok").await?;
    let token = login::finish(&p, &cookie, &query).await?;
    assert!(
        authenticate(&p, &token)
            .await?
            .allowed("w", "profile", "api", "restart")
    );
    let (cookie, query) = flow(&p, &ticket, "ok").await?;
    assert!(login::finish(&p, &cookie, &query).await.is_err());
    manage(
        &p,
        &Actor::root(),
        &json!({"kind":"users","action":"remove","value":{"id":"dev"}}),
    )
    .await?;
    assert!(authenticate(&p, &token).await.is_err());
    let (cookie, query) = flow(&p, &Value::Null, "ok").await?;
    assert!(login::finish(&p, &cookie, &query).await.is_err());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
#[ignore = "portal integration suite starts a loopback OIDC provider"]
async fn bootstrap_setup_encrypts_provider_and_cannot_replace_it() -> Result<()> {
    let issuer = provider().await?;
    let (p, dir) = fixture(json!({}), true).await?;
    let link = bootstrap(&p).await?;
    let mut input = json!({"bootstrap":"invalid","oidc":{"issuer":issuer,"client_id":"portal","client_secret":"test-secret"}});
    assert!(super::setup::configure(&p, &input).await.is_err());
    input["bootstrap"] = json!(link.split_once('=').unwrap().1);
    assert!(super::setup::configure(&p, &input).await?["configured"] == true);
    assert!(super::setup::configure(&p, &input).await.is_err());
    let data = std::fs::read_to_string(dir.join("oidc.json"))?;
    assert!(!data.contains("test-secret"));
    let cfg: Value = serde_json::from_slice(&p.db.decrypt("oidc", &data)?)?;
    assert_eq!(
        p.secret(cfg["client_secret"].as_str().unwrap())?,
        "test-secret"
    );
    assert!(p.db.list(RecordKind::Users).await?.is_empty());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
async fn changed_policy_is_enforced_on_existing_bearer_without_restarting() -> Result<()> {
    let mut cfg = json!({"version":1,"oidc":{"issuer":"https://issuer.test","client_id":"portal"},
         "users":[{"id":"subject","roles":["operator"]}]});
    let (p, dir) = fixture(cfg.clone(), true).await?;
    let token = session::issue(&p, &cfg, &cfg["users"][0], &Value::Null, now(), None).await?;
    assert!(
        authenticate(&p, &token)
            .await?
            .allowed("a", "dev", "api", "restart")
    );
    cfg["users"][0]["grants"] = json!([{"resource":"api","deny":["restart"]}]);
    std::fs::write(&p.path, yaml_serde::to_string(&cfg)?)?;
    assert!(
        !authenticate(&p, &token)
            .await?
            .allowed("a", "dev", "api", "restart")
    );
    cfg["users"] = json!([]);
    std::fs::write(&p.path, yaml_serde::to_string(&cfg)?)?;
    assert!(authenticate(&p, &token).await.is_err());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
