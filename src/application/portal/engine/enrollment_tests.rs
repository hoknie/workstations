use super::{enrollment, tests::fixture};
use crate::portal::Actor;
use anyhow::Result;
use serde_json::json;

#[tokio::test]
async fn pending_tickets_hide_secrets_and_do_not_revoke_devices() -> Result<()> {
    let (p, dir, _) = fixture().await?;
    let actor = Actor::root();
    let first = enrollment::issue(&p, &actor, &json!({"name":"Demo"})).await?;
    let id = first["id"].as_str().unwrap();
    let token = first["token"].as_str().unwrap();
    assert_eq!(
        crate::portal::enrollments::pending(&p).await?,
        json!([{"id":id,"name":"Demo","expires":first["expires"]}])
    );
    enrollment::revoke_pending(&p, &actor, id).await?;
    assert!(enrollment::redeem(&p, token).await.is_err());
    let second = enrollment::issue(&p, &actor, &json!({"name":"Demo"})).await?;
    let device = enrollment::redeem(&p, second["token"].as_str().unwrap()).await?;
    assert_eq!(crate::portal::enrollments::pending(&p).await?, json!([]));
    let id = second["id"].as_str().unwrap();
    assert!(enrollment::revoke_pending(&p, &actor, id).await.is_err());
    assert_eq!(
        enrollment::connected(&p, device["credential"].as_str().unwrap()).await?,
        id
    );
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
