use super::{authenticate, session, session_grant::SessionGrant, tests::fixture};
use crate::portal::now;
use anyhow::Result;
use serde_json::{Value, json};
#[tokio::test]
async fn changed_policy_is_enforced_on_existing_bearer_without_restarting() -> Result<()> {
    let mut cfg = json!({"version":1,"oidc":{"issuer":"https://issuer.test","client_id":"portal"},
         "users":[{"id":"subject","roles":["operator"]}]});
    let (p, dir) = fixture(cfg.clone(), true).await?;
    let token = session::issue(
        &p,
        &cfg,
        SessionGrant {
            identity: &cfg["users"][0],
            groups: &Value::Null,
            authenticated: now(),
            parent: None,
        },
    )
    .await?;
    assert!(
        authenticate(&p, &token)
            .await?
            .allowed("a", "dev", "api", "restart")
    );
    cfg["users"][0]["grants"] = json!([{"resource":"api","deny":["restart"]}]);
    std::fs::write(&p.configuration.path, yaml_serde::to_string(&cfg)?)?;
    assert!(
        !authenticate(&p, &token)
            .await?
            .allowed("a", "dev", "api", "restart")
    );
    cfg["users"] = json!([]);
    std::fs::write(&p.configuration.path, yaml_serde::to_string(&cfg)?)?;
    assert!(authenticate(&p, &token).await.is_err());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
